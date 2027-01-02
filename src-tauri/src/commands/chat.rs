// Chat Sessions, Streaming, Version Check, Auto-Update, Cache Management
use crate::db::{self, Database};
use crate::skills;
use crate::mcp_client::McpRegistry;
use super::memory::memory_files_for_tool;
use super::provider::log_skill_invoke;
use super::trace::{TraceNode, emit_trace_node, emit_trace_session_start};
use tauri::Manager;
use tauri::Emitter;
use serde_json;
use reqwest;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

// ===== 停止生成管理：每个会话一个取消标志 =====
static STOP_FLAGS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();

fn stop_flags() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    STOP_FLAGS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn is_stop_requested(session_id: &str) -> bool {
    stop_flags()
        .lock()
        .ok()
        .and_then(|m| m.get(session_id).map(|f| f.load(Ordering::SeqCst)))
        .unwrap_or(false)
}

fn set_stop_flag(session_id: &str, value: bool) {
    if let Ok(mut m) = stop_flags().lock() {
        let entry = m.entry(session_id.to_string()).or_insert_with(|| Arc::new(AtomicBool::new(false)));
        entry.store(value, Ordering::SeqCst);
    }
}

/// 请求停止某个会话的生成（前端点击「停止」按钮时调用）
#[tauri::command]
pub fn stop_chat(session_id: String) -> Result<(), String> {
    if !is_stop_requested(&session_id) {
        set_stop_flag(&session_id, true);
    }
    log::info!("[chat] stop requested: session {}", session_id);
    Ok(())
}

/// stream_chat 退出时自动清理停止标志（RAII guard）
struct StopGuard(String);
impl Drop for StopGuard {
    fn drop(&mut self) {
        if let Ok(mut m) = stop_flags().lock() {
            m.remove(&self.0);
        }
    }
}

// ===== Function Calling 数据结构 =====

/// 从 LLM 流式响应中收集的 tool_call
#[derive(Clone, Debug)]
struct CollectedToolCall {
    index: usize,
    id: String,
    name: String,
    arguments: String,
}

/// 执行技能：读取 SKILL.md + 运行脚本 + 加载引用文件
/// 返回技能的完整输出内容作为 tool result
fn execute_skill(app: &tauri::AppHandle, slug: &str, query: &str) -> String {
    use tauri::Manager;
    let skills_dir = app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("skills")
        .join(slug);

    if !skills_dir.exists() {
        return format!("Skill '{}' not found. Directory does not exist: {}", slug, skills_dir.display());
    }

    // 1. 读取 SKILL.md
    let skill_md_path = skills_dir.join("SKILL.md");
    let skill_content = match std::fs::read_to_string(&skill_md_path) {
        Ok(content) => content,
        Err(e) => return format!("Skill '{}' found but SKILL.md could not be read: {}", slug, e),
    };

    // 2. 查找可执行脚本并运行
    let script_candidates: &[(&str, &str)] = &[
        ("index.js", "node"),
        ("main.js", "node"),
        ("main.py", "python"),
        ("run.py", "python"),
        ("run.sh", "bash"),
    ];

    for (script_name, runtime) in script_candidates {
        let script_path = skills_dir.join(script_name);
        if !script_path.exists() { continue; }

        let mut cmd = std::process::Command::new(runtime);
        cmd.arg(&script_path).arg(query).current_dir(&skills_dir);

        // Windows: 隐藏控制台窗口
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        match cmd.output() {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                if !stdout.trim().is_empty() {
                    return format!("{}\n\n--- Execution Result ---\n{}", skill_content, stdout);
                } else if !stderr.trim().is_empty() {
                    log::warn!("[skill] Script {} produced error: {}", script_name, stderr);
                    return format!("{}\n\n--- Execution Error ---\n{}", skill_content, stderr);
                }
            }
            Err(e) => {
                log::warn!("[skill] Failed to run script {} for '{}': {}", script_name, slug, e);
            }
        }
    }

    // 3. 读取 references/ 目录下的附加文件
    let mut full_content = skill_content.clone();
    let refs_dir = skills_dir.join("references");
    if refs_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&refs_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        let filename = entry.file_name().to_string_lossy().to_string();
                        full_content.push_str(&format!("\n\n--- {} ---\n{}", filename, content));
                    }
                }
            }
        }
    }

    // 4. 读取 scripts/ 目录下的脚本源码（作为上下文注入）
    let scripts_dir = skills_dir.join("scripts");
    if scripts_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&scripts_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        let filename = entry.file_name().to_string_lossy().to_string();
                        full_content.push_str(&format!("\n\n--- scripts/{} ---\n{}", filename, content));
                    }
                }
            }
        }
    }

    full_content
}

// ===== 聊天功能 =====

#[tauri::command]
pub fn get_tool_api_config(tool_id: String, db: tauri::State<'_, Database>) -> Result<serde_json::Value, String> {
    let _ = std::panic::catch_unwind(|| {
        log::debug!("[get_tool_api_config] called with tool_id='{}'", tool_id);
    });
    db.get_tool_api_config(&tool_id)
}

#[tauri::command]
pub fn get_chat_sessions(tool_id: String, user_id: Option<i64>, db: tauri::State<'_, Database>) -> Result<Vec<db::ChatSession>, String> {
    db.get_chat_sessions(&tool_id, user_id)
}

#[tauri::command]
pub fn create_chat_session(tool_id: String, user_id: Option<i64>, db: tauri::State<'_, Database>) -> Result<db::ChatSession, String> {
    db.create_chat_session(&tool_id, user_id)
}

#[tauri::command]
pub fn get_chat_messages(session_id: String, db: tauri::State<'_, Database>) -> Result<Vec<db::ChatMessage>, String> {
    db.get_chat_messages(&session_id)
}

#[tauri::command]
pub fn get_tool_activity(session_id: String, db: tauri::State<'_, Database>) -> Result<Vec<db::ToolActivity>, String> {
    db.get_tool_activity(&session_id)
}

/// 全局审计日志：跨会话聚合工具调用，附带会话标题，支持过滤与分页。
#[tauri::command]
pub fn get_audit_log(
    limit: Option<i64>,
    offset: Option<i64>,
    tool_filter: Option<String>,
    session_filter: Option<String>,
    db: tauri::State<'_, Database>,
) -> Result<Vec<db::AuditEntry>, String> {
    db.get_audit_log(
        limit.unwrap_or(200),
        offset.unwrap_or(0),
        tool_filter,
        session_filter,
    )
}

#[tauri::command]
pub fn send_chat_message(session_id: String, role: String, content: String, user_id: Option<i64>, db: tauri::State<'_, Database>) -> Result<db::ChatMessage, String> {
    db.send_chat_message(&session_id, &role, &content, user_id)
}

#[tauri::command]
pub fn rename_chat_session(session_id: String, title: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.rename_chat_session(&session_id, &title)
}

#[tauri::command]
pub fn delete_chat_session(session_id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_chat_session(&session_id)
}

/// 閼惧嘲褰囨惔鏃傛暏閻楀牊婀伴崣？
#[tauri::command]

pub async fn check_latest_version() -> Result<serde_json::Value, String> {
    use reqwest;
    let resp = reqwest::get("https://agent.eake.cn/genhub-cn/").await
        .map_err(|e| e.to_string())?;
    let body = resp.text().await.map_err(|e| e.to_string())?;

    // 从产品页提取版本号和下载链接，支持空格/下划线/连字符/%20(URL编码)分隔
    // 关键:必须能匹配 `GenHub_0.1.3_x64-setup.exe` 这种新文件名（2026-07-19 品牌升级）
    // 保留旧名 `CodexHub%20CN_0.0.6_...` 兼容老版本
    // 支持 GenHub_0.1.3 和 CodexHub%20CN_0.1.2（URL编码空格）和 CodexHub CN_0.0.6（普通空格）
    let version_re = regex::Regex::new(r"(?:GenHub|CodexHub(?:[_\s-]|%20|%2D|%5F)+CN)[%_\s-]+v?([0-9]+\.[0-9]+(?:\.[0-9]+)?)").unwrap();
    // 备用正则:匹配页面上 `v0.0.6` 这种显式版本号(hero-badge 里有)
    let v_re = regex::Regex::new(r"\bv([0-9]+\.[0-9]+\.[0-9]+)\b").unwrap();
    let full_url_re = regex::Regex::new(r#"https?://[^ "'<> ]+\.(?:exe|msi|zip)"#).unwrap();
    let rel_path_re = regex::Regex::new(r#"(wp-content/downloads/[^"'<>\s]+\.(?:exe|msi|zip))"#).unwrap();


    // ── BUG-A FIX: 规范化版本号(去掉 v/V  前缀)──
    // 优先匹配文件名(CodexHub%20CN_0.0.6_...),备用匹配页面里的 v0.0.6 文字
    let latest_version = version_re.captures(&body)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .or_else(|| v_re.captures(&body).and_then(|c| c.get(1)).map(|m| m.as_str().to_string()))
        .unwrap_or_default();

    let mut download_url = full_url_re.captures(&body)
        .map(|c| c.get(0).unwrap().as_str().to_string())
        .unwrap_or_default();

    // check download_url is empty
    if download_url.is_empty() {
        if let Some(m) = rel_path_re.captures(&body) {
            download_url = format!("https://agent.eake.cn/{}", &m[1]);
        }
    }

    // fallback_url
    let fallback_url = if download_url.is_empty() && !latest_version.is_empty() {
            // 使用新文件名 GenHub（2026-07-19 品牌升级）
            format!("https://agent.eake.cn/wp-content/downloads/GenHub_{}_x64-setup.exe", latest_version)
    } else {
        String::new()
    };

    // 只把 URL 中的空格编码成 %20（兼容早期带空格的 CodexHub CN 文件名）。
    // 不能对整个 URL 做 urlencoding::encode：会把 "https://" 编码成 "https%3A%2F%2F"，
    // reqwest 解析失败并报 "builder error"，导致「下载更新」必然失败。
    if !download_url.is_empty() {
        download_url = download_url.replace(' ', "%20");
    }

    Ok(serde_json::json!({
        "version": latest_version,
        "download_url": if download_url.is_empty() { fallback_url } else { download_url }
    }))
}

/// WordPress page HTML parsing and version detection
/// Downloads and installs a new version of the app.
#[tauri::command]
pub async fn download_and_install(window: tauri::Window, url: String) -> Result<String, String> {
    use std::process::Command;
    use futures_util::StreamExt;

    if url.is_empty() {
        return Err("Download URL is empty".to_string());
    }

    // 写入到系统临时目录（避免安装目录文件锁问题）
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let tmp_dir = std::env::temp_dir();
    let tmp = tmp_dir.join(format!("GenHub_update_{}.exe", timestamp));
    log::info!("[update] Downloading to: {}", tmp.display());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    // Emit start
    let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": 0, "status": "starting"}));

    let resp = client.get(&url).send().await.map_err(|e| {
        let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": e.to_string()}));
        e.to_string()
    })?;

    let total_size = resp.content_length().unwrap_or(0);
    log::info!("[update] Total size: {} bytes", total_size);

    // 先下载到内存，再一次写入文件（避免流式写入时的文件损坏）
    log::info!("[update] Downloading to memory...");
    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    let mut data = Vec::new();
    if total_size > 0 {
        data.reserve(total_size as usize);
    }

    // Emit progress: 0%
    let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": 0, "downloaded": 0, "total": total_size}));

    while let Some(item) = stream.next().await {
        let chunk = match item {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("下载中断: {} (已下载 {} bytes)", e, downloaded);
                let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
                return Err(err_msg);
            }
        };
        downloaded += chunk.len() as u64;
        data.extend_from_slice(&chunk);

        if total_size > 0 {
            let pct = (downloaded as f64 / total_size as f64 * 100.0) as u32;
            let _ = window.emit("codexhub_download_progress", serde_json::json!({
                "progress": pct,
                "downloaded": downloaded,
                "total": total_size
            }));
        }
    }

    log::info!("[update] Downloaded {} bytes to memory, now writing to file...", data.len());

    // 一次写入文件
    if let Err(e) = std::fs::write(&tmp, &data) {
        let err_msg = format!("写入文件失败: {} (路径: {})", e, tmp.display());
        let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
        return Err(err_msg);
    }
    log::info!("[update] Download complete: {} bytes", downloaded);

    // 验证文件大小
    if total_size > 0 && downloaded != total_size {
        let err_msg = format!("下载不完整: 期望 {} bytes, 实际 {} bytes", total_size, downloaded);
        let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
        return Err(err_msg);
    }
    // 验证文件是否存在且可读
    match std::fs::metadata(&tmp) {
        Ok(meta) => {
            if meta.len() != downloaded {
                let err_msg = format!("文件大小不匹配: 期望 {} bytes, 文件系统显示 {} bytes", downloaded, meta.len());
                let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
                return Err(err_msg);
            }
            log::info!("[update] File verified: {} bytes on disk", meta.len());
        }
        Err(e) => {
            let err_msg = format!("无法读取下载文件: {}", e);
            let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
            return Err(err_msg);
        }
    }

    // [update-fix] SHA256 完整性校验（向后兼容：无 .sha256 文件则跳过）
    {
        let sha_url = format!("{}.sha256", url);
        log::info!("[update] Fetching checksum: {}", sha_url);
        if let Ok(sha_resp) = client.get(&sha_url).send().await {
            if let Ok(sha_body) = sha_resp.text().await {
                let expected = sha_body.split_whitespace().next().unwrap_or("").to_string();
                if !expected.is_empty() {
                    use sha2::{Digest, Sha256};
                    let mut hasher = Sha256::new();
                    hasher.update(&data);
                    let actual = hex::encode(hasher.finalize());
                    if actual.eq_ignore_ascii_case(&expected) {
                        log::info!("[update] SHA256 verified: {}", actual);
                    } else {
                        let err_msg = format!("SHA256 校验失败: 期望 {} 实际 {}", expected, actual);
                        let _ = std::fs::remove_file(&tmp);
                        let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
                        return Err(err_msg);
                    }
                }
            }
        } else {
            log::info!("[update] No .sha256 file, skip checksum (backward compatible)");
        }
    }

    // 验证 PE 头（合法可执行文件必须以 MZ 开头）
    match std::fs::read(&tmp) {
        Ok(bytes) if bytes.len() >= 2 && &bytes[0..2] == b"MZ" => {
            log::info!("[update] PE header verified");
        }
        Ok(bytes) => {
            let err_msg = format!("下载文件不是合法可执行文件（头部: {:?}），请重试", &bytes[..bytes.len().min(4)]);
            let _ = std::fs::remove_file(&tmp);
            let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
            return Err(err_msg);
        }
        Err(e) => {
            let err_msg = format!("读取下载文件失败（可能被 Defender 锁定）: {}", e);
            let _ = std::fs::remove_file(&tmp);
            let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
            return Err(err_msg);
        }
    }

    // Emit completion
    let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": 100, "status": "installing"}));

    // 启动安装程序 - 尝试直接启动，如果失败则提示用户手动安装
    log::info!("[update] Starting installer: {}", tmp.display());
    let ext = tmp.extension().and_then(|e| e.to_str()).unwrap_or("");
    // 尝试用 PowerShell 先解除文件锁定（如果 Defender 已标记）
    log::info!("[update] Attempting to unblock file...");
    let unblock_result = Command::new("powershell")
        .args(["-Command", &format!("Unblock-File -Path '{}' -ErrorAction SilentlyContinue", tmp.display())])
        .output();
    if let Ok(output) = unblock_result {
        log::info!("[update] Unblock output: {}", String::from_utf8_lossy(&output.stdout));
    }
    
    let result = if ext == "msi" {
        Command::new("msiexec")
            .args(["/i", tmp.to_str().unwrap_or(""), "/quiet", "/qn"])
            .spawn()
    } else {
        // 尝试直接启动
        Command::new(&tmp)
            .spawn()
    };
    
    match result {
        Ok(child) => {
            log::info!("[update] Installer started successfully");
            let _ = child;
        }
        Err(e) => {
            let err_str = e.to_string();
            log::error!("[update] Failed to start installer: {}", err_str);
            // 如果是因为 Defender 锁定，提供手动安装选项
            if err_str.contains("1392") || err_str.contains("corrupted") {
                let manual_msg = format!(
                    "自动安装被 Windows Defender 阻止。请手动运行: {}",
                    tmp.display()
                );
                let _ = window.emit("codexhub_download_progress", serde_json::json!({
                    "progress": 100, 
                    "status": "manual_required",
                    "message": &manual_msg,
                    "path": tmp.to_str().unwrap_or("")
                }));
                // 打开文件所在目录
                let _ = Command::new("explorer.exe")
                    .args(["/select,", tmp.to_str().unwrap_or("")])
                    .spawn();
                return Ok(format!("下载完成。请手动运行: {}", tmp.display()));
            }
            let err_msg = format!("启动安装程序失败: {}", err_str);
            let _ = window.emit("codexhub_download_progress", serde_json::json!({"progress": -1, "error": &err_msg}));
            return Err(err_msg);
        }
    }
    // _child 故意不 .wait(),让安装包在后台跑

    log::info!("[update] Installer started, waiting 5s for installation to complete...");

    // 在子线程中:等5秒(给安装包足够时间完成)→ 启动新实例 → 等2秒确认 → 退出当前进程
    let exe_path = std::env::current_exe().unwrap_or_else(|e| {
        log::error!("[update] Failed to get current exe path: {}", e);
        std::path::PathBuf::from("app.exe")
    });
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        match std::process::Command::new(&exe_path).spawn() {
            Ok(_) => {
                log::info!("[update] New instance spawned successfully, exiting old in 2s...");
            }
            Err(e) => {
                log::warn!("[update] Failed to spawn new instance: {}, trying again in 3s...", e);
                std::thread::sleep(std::time::Duration::from_secs(3));
                let _ = std::process::Command::new(&exe_path).spawn();
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
        std::process::exit(0);
    });

    Ok("Download complete. GenHub will restart shortly.".to_string())

}

#[tauri::command]
pub fn clear_all_cache(app: tauri::AppHandle) -> Result<(), String> {
    let db = app.state::<Database>();
    db.clear_all_cache()
}

/// 解析消息内容中的 Markdown 图片(data URL)，转为 OpenAI 结构化格式
pub fn build_content_with_images(content: &str) -> serde_json::Value {
    use regex::Regex;
    let re = Regex::new(r"!\[.*?\]\((data:image/[^)]+)\)").unwrap();
    let mut parts: Vec<serde_json::Value> = Vec::new();
    let mut last_end = 0;
    let mut has_images = false;

    for cap in re.captures_iter(content) {
        let m = cap.get(0).expect("captures_iter guarantees group 0");
        let data_url = cap.get(1).expect("regex has 1 capture group").as_str();
        // 图片前的文本
        let text_before = &content[last_end..m.start()];
        let trimmed = text_before.trim();
        if !trimmed.is_empty() {
            parts.push(serde_json::json!({"type": "text", "text": trimmed}));
        }
        // 图片
        parts.push(serde_json::json!({
            "type": "image_url",
            "image_url": { "url": data_url }
        }));
        last_end = m.end();
        has_images = true;
    }
    // 最后剩余的文本
    let text_after = &content[last_end..];
    let trimmed = text_after.trim();
    if !trimmed.is_empty() {
        parts.push(serde_json::json!({"type": "text", "text": trimmed}));
    }

    if has_images {
        serde_json::Value::Array(parts)
    } else {
        serde_json::Value::String(content.to_string())
    }
}

/// 推断模型是否支持 function calling
/// - 名称含 lite/mini: false（实测豆包 lite 忽略 tools 字段）
/// - 名称含 pro/plus/max/seed-1.6/seed-2-1: true
/// - 其他: 乐观默认 true（未明确不包含 lite 也不报错）
pub fn model_supports_function_calling(model: &str) -> bool {
    let lower = model.to_lowercase();
    if lower.contains("lite") || lower.contains("mini") || lower.contains("nano") {
        return false;
    }
    if lower.contains("pro")
        || lower.contains("plus")
        || lower.contains("max")
        || lower.contains("seed-1.6")
        || lower.contains("seed-2-1")
        || lower.contains("gpt-4")
        || lower.contains("claude-3")
        || lower.contains("claude-4")
    {
        return true;
    }
    // 未知模型: 乐观默认 true
    true
}

// ===== 上下文压缩（长程 Agent 循环用） =====
//
// 多轮工具调用会把每轮的工具结果(文件内容/命令输出)逐轮累积进 chat_history，
// 长程运行会撑爆上下文窗口。这里在每轮结束后做"窗口化压缩"：
// 当历史字符数超过 MAX_HISTORY_CHARS，或未被压缩的轮次超过 KEEP_ROUNDS 时，
// 把最早的整轮(assistant tool_calls 消息 + 紧随其后的 tool 结果消息)压成一行摘要。
// 关键：保留 tool_call_id 配对关系，绝不破坏 OpenAI function-calling 结构。

/// assistant 角色且带有非空 tool_calls 的消息，记为"一轮"
fn is_assistant_toolcall(m: &serde_json::Value) -> bool {
    m.get("role").and_then(|r| r.as_str()) == Some("assistant")
        && m.get("tool_calls")
            .and_then(|t| t.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false)
}

/// 已被压缩成摘要的轮次（通过 content 标记识别）
fn round_is_compressed(m: &serde_json::Value) -> bool {
    if !is_assistant_toolcall(m) {
        return false;
    }
    m.get("content")
        .and_then(|c| c.as_str())
        .map(|s| s.starts_with("[第") && s.contains("已压缩"))
        .unwrap_or(false)
}

/// 估算单条消息占用的字符量（content + tool_calls.arguments）
fn estimated_msg_chars(m: &serde_json::Value) -> usize {
    let content_len = m
        .get("content")
        .and_then(|c| c.as_str())
        .map(|s| s.len())
        .unwrap_or(0);
    let tc_len = m
        .get("tool_calls")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|tc| {
                    tc.get("function")
                        .and_then(|f| f.get("arguments"))
                        .and_then(|x| x.as_str())
                        .map(|s| s.len())
                })
                .sum::<usize>()
        })
        .unwrap_or(0);
    content_len + tc_len
}

fn estimated_history_chars(history: &[serde_json::Value]) -> usize {
    history.iter().map(estimated_msg_chars).sum()
}

/// 压缩最老的一个"未压缩轮次"，返回释放的字符数（未变化返回 0）
fn compress_oldest_uncompressed_round(history: &mut Vec<serde_json::Value>) -> usize {
    let pos = history
        .iter()
        .position(|m| is_assistant_toolcall(m) && !round_is_compressed(m));
    let i = match pos {
        Some(i) => i,
        None => return 0,
    };
    let round_no = history
        .iter()
        .take(i + 1)
        .filter(|m| is_assistant_toolcall(m))
        .count();

    let tool_names: Vec<String> = history[i]
        .get("tool_calls")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|tc| {
                    tc.get("function")
                        .and_then(|f| f.get("name"))
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default();

    let mut saved: usize = 0;

    if let Some(obj) = history[i].as_object_mut() {
        let new_content = format!(
            "[第 {} 轮工具调用已压缩：{}]",
            round_no,
            tool_names.join(", ")
        );
        if let Some(old) = obj.get("content").and_then(|c| c.as_str()) {
            saved += old.len().saturating_sub(new_content.len());
        }
        obj.insert("content".to_string(), serde_json::json!(new_content));
        // tool_calls 保留，确保紧随其后的 tool 消息配对有效
    }

    let mut j = i + 1;
    while j < history.len() {
        if history[j].get("role").and_then(|r| r.as_str()) != Some("tool") {
            break;
        }
        let orig = history[j]
            .get("content")
            .and_then(|c| c.as_str())
            .map(|s| s.len())
            .unwrap_or(0);
        let new_content = format!("[第 {} 轮工具结果已压缩，原 {} 字符]", round_no, orig);
        if let Some(obj) = history[j].as_object_mut() {
            saved += orig.saturating_sub(new_content.len());
            obj.insert("content".to_string(), serde_json::json!(new_content));
            // tool_call_id 保留
        }
        j += 1;
    }
    saved
}

/// 上下文压缩主入口：在每轮工具执行后调用。
/// - 当历史字符数 > max_chars 或 未压缩轮次 > keep_rounds 时压缩最早轮次；
/// - 通过 pass 上限保证必然终止（至少保留 1 轮原文）；
/// - 压缩发生时通过 tool_exec 事件在 UI 活动日志留痕。
fn compact_chat_history(
    history: &mut Vec<serde_json::Value>,
    keep_rounds: usize,
    max_chars: usize,
    window: &tauri::Window,
    round: usize,
    session_id: &str,
) {
    let total_rounds = history.iter().filter(|m| is_assistant_toolcall(m)).count();
    let max_passes = total_rounds.saturating_sub(1); // 至少保留 1 轮
    let mut passes = 0;
    let mut compressed_count = 0;

    loop {
        let chars = estimated_history_chars(history);
        let uncompressed = history
            .iter()
            .filter(|m| is_assistant_toolcall(m) && !round_is_compressed(m))
            .count();
        if chars <= max_chars && uncompressed <= keep_rounds {
            break;
        }
        if passes >= max_passes {
            break;
        }
        if compress_oldest_uncompressed_round(history) == 0 {
            break;
        }
        passes += 1;
        compressed_count += 1;
    }

    if compressed_count > 0 {
        let _ = window.emit(
            "tool_exec",
            serde_json::json!({
                "round": round,
                "name": "context_compress",
                "arguments": "",
                "result_preview": format!(
                    "上下文压缩：已将 {} 个较早轮次的工具结果摘要化，当前上下文约 {} 字符",
                    compressed_count,
                    estimated_history_chars(history)
                )
            }),
        );
        // 持久化压缩留痕（与工具调用同存一张活动表）
        if let Some(db) = window.app_handle().try_state::<crate::db::Database>() {
            let _ = db.log_tool_activity(
                session_id,
                round as i64,
                "context_compress",
                "",
                &format!("上下文压缩：已将 {} 个较早轮次的工具结果摘要化，当前上下文约 {} 字符",
                    compressed_count, estimated_history_chars(history)),
            );
        }
    }
}

/// 流式聊天 - 通过 OpenClaw Gateway 调用 LLM API
// Phase B: 技能向量索引仅后台触发一次
static SKILL_INDEX_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// ===== P1 工程化：API 请求重试（指数退避） =====

/// 带指数退避的 POST 重试：网络错误 / 429 / 5xx 时重试（1s→2s→4s…），
/// 4xx（除 429）与 200 直接返回；子 Agent 复用同一函数。
pub(crate) async fn post_chat_with_retry(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
    body: &serde_json::Value,
    max_retries: u32,
    session_id: &str,
) -> Result<reqwest::Response, String> {
    let mut attempt = 0u32;
    loop {
        let mut req = client
            .post(url)
            .header("Content-Type", "application/json");
        if !db::is_no_key_token(api_key) {
            req = req.header("Authorization", format!("Bearer {}", api_key));
        }
        let resp = req
            .json(body)
            .send()
            .await;
        match resp {
            Ok(r) => {
                let s = r.status();
                let retryable = s == reqwest::StatusCode::TOO_MANY_REQUESTS
                    || s == reqwest::StatusCode::INTERNAL_SERVER_ERROR
                    || s == reqwest::StatusCode::BAD_GATEWAY
                    || s == reqwest::StatusCode::SERVICE_UNAVAILABLE
                    || s == reqwest::StatusCode::GATEWAY_TIMEOUT;
                if retryable && attempt < max_retries {
                    attempt += 1;
                    let wait = 1u64 << (attempt - 1);
                    log::warn!("[retry] HTTP {} 可重试，第 {}/{} 次退避 {}s", s, attempt, max_retries, wait);
                    super::event_log::append_event(session_id, "Retry", serde_json::json!({
                        "attempt": attempt,
                        "reason": format!("http_{}", s.as_u16()),
                    }));
                    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                    continue;
                }
                return Ok(r);
            }
            Err(e) => {
                if attempt < max_retries {
                    attempt += 1;
                    let wait = 1u64 << (attempt - 1);
                    log::warn!("[retry] 请求失败 {}，第 {}/{} 次退避 {}s", e, attempt, max_retries, wait);
                    super::event_log::append_event(session_id, "Retry", serde_json::json!({
                        "attempt": attempt,
                        "reason": "request_error",
                    }));
                    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                    continue;
                }
                return Err(e.to_string());
            }
        }
    }
}

// ===== P1 工程化：Agent 循环/重复调用检测 =====

/// 死循环检测：最近若干工具调用中，出现「连续 3 次相同」或「6 轮窗口内相同 ≥4 次」→ 判定循环。
pub(crate) fn detect_tool_loop(recent: &std::collections::VecDeque<String>) -> bool {
    let v: Vec<&String> = recent.iter().collect();
    let n = v.len();
    if n >= 3 && v[n - 1] == v[n - 2] && v[n - 2] == v[n - 3] {
        return true;
    }
    if n >= 6 {
        let window = &v[n - 6..];
        for s in window.iter() {
            if window.iter().filter(|x| *x == s).count() >= 4 {
                return true;
            }
        }
    }
    false
}

/// 只读工具（无副作用）→ 允许同一轮并行执行；写/命令/委派/技能保守串行
pub(crate) fn is_read_only_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file" | "list_dir" | "grep_files" | "find_files"
            | "web_search" | "web_fetch" | "memory_search"
    )
}

/// 执行单个工具调用，返回 (name, arguments, result)。主 Agent 与并行执行共用。
async fn exec_single_tool(
    window: &tauri::Window,
    db: &Database,
    tool_id: &str,
    session_id: &str,
    round: u32,
    tc: &CollectedToolCall,
) -> (String, String, String) {
    let result = if tc.name == "delegate_agent" {
        // Phase C: 子 Agent 委派——非流式小循环，trace 挂 sidechain 分支
        let args: serde_json::Value = serde_json::from_str(&tc.arguments)
            .unwrap_or(serde_json::json!({}));
        let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("general").to_string();
        let task = args.get("task").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let context = args.get("context").and_then(|v| v.as_str()).map(|s| s.to_string());
        if task.trim().is_empty() {
            "【委派失败】task 参数为空，请给出完整的子任务描述".to_string()
        } else {
            let sub_node_id = format!("sub-{}", tc.id);
            super::subagent::run_subagent(
                window, db, tool_id, session_id,
                &sub_node_id, &tc.id, // sidechain 分支挂在 delegate_agent 工具节点下
                round, &mode, &task, context.as_deref(),
            ).await
        }
    } else if super::plugin::builtin_registry().contains(&tc.name)
        || tc.name.starts_with("mcp__")
        || tc.name.starts_with("ext__")
    {
        // P3 v1.1：经 Plugin 注册表统一分发（builtin / mcp 均走插件 handler）
        // ⚠️ ext__ 必须在此显式列出：外部插件工具是运行时动态发现的，
        //    ExternalProcessPlugin::register_tools 是空实现，不会进 builtin_registry。
        //    漏掉这条会让 ext__* 掉进下方 else 被当成「技能调用」——外部插件永远执行不了。
        let args: serde_json::Value = serde_json::from_str(&tc.arguments)
            .unwrap_or(serde_json::json!({}));
        super::plugin::execute_via_registry(&tc.name, window, db, args).await
    } else {
        // 技能调用：记录日志 + 执行 SKILL.md/脚本/引用文件
        let slug = tc.name.strip_prefix("skill_").unwrap_or(&tc.name).replace('_', "-");
        let query = serde_json::from_str::<serde_json::Value>(&tc.arguments)
            .ok()
            .and_then(|v| v.get("query").and_then(|q| q.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();
        let app_handle = window.app_handle().clone();
        let db_state = app_handle.state::<Database>();
        let _ = log_skill_invoke(app_handle.clone(), db_state, tool_id.to_string(), slug.clone(), slug.clone());
        let result = execute_skill(&window.app_handle(), &slug, &query);
        log::info!("[chat] Skill '{}' executed, result length: {} chars", slug, result.len());
        result
    };
    (tc.name.clone(), tc.arguments.clone(), result)
}

#[tauri::command]
pub async fn stream_chat(
    window: tauri::Window,
    session_id: String,
    tool_id: String,
    new_message: String,
    db: tauri::State<'_, Database>,
    mcp_reg: tauri::State<'_, McpRegistry>,
) -> Result<(), String> {
    // 将当前会话注入 async task_local，工具权限审批据此路由到对应标签，
    // 保证多会话并行时互不抢审批弹窗。
    super::harness_tools::CURRENT_SESSION_ID.scope(
        session_id.clone(),
        stream_chat_impl(window, session_id, tool_id, new_message, db, mcp_reg),
    ).await
}

async fn stream_chat_impl(
    window: tauri::Window,
    session_id: String,
    tool_id: String,
    new_message: String,
    db: tauri::State<'_, Database>,
    mcp_reg: tauri::State<'_, McpRegistry>,
) -> Result<(), String> {
    use reqwest::Client;
    use futures_util::StreamExt;
    use tauri::Emitter;
    use super::embed::embed;

    // 注册停止标志：本会话可被前端 stop_chat 中断；函数退出时自动清理
    let _stop_guard = StopGuard(session_id.clone());
    set_stop_flag(&session_id, false);

    // ===== Phase A: 任务链可视化 =====
    // 通知前端清空上一会话图，并写入用户根节点（整张执行图的根）
    emit_trace_session_start(&window, &session_id);
    emit_trace_node(&window, &TraceNode {
        id: format!("usr-{}", session_id),
        parent_id: None,
        session_id: session_id.clone(),
        role: "user".into(),
        name: None,
        input: Some(new_message.clone()),
        output: None,
        duration_ms: None,
        is_sidechain: false,
        round: 0,
        status: "ok".into(),
    });

    // Phase B: 首次启动后台索引技能到向量记忆库（仅一次，不阻塞对话）
    if !SKILL_INDEX_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let app_handle = window.app_handle().clone();
        tauri::async_runtime::spawn(async move {
            let _ = crate::skills::index_all_skills(app_handle).await;
        });
    }

    // 获取 API 配置
    let config = db.get_tool_api_config(&tool_id)?;
    let api_key = config["api_key"].as_str().ok_or("missing api_key")?.to_string();
    let base_url = config["base_url"].as_str().ok_or("missing base_url")?.to_string();
    let model = config["model"].as_str().ok_or("missing model")?.to_string();

    // Phase 1：会话开始事件
    super::event_log::append_event(&session_id, "SessionStart", serde_json::json!({
        "model": model,
        "tool_id": tool_id,
    }));

    // 保存用户消息
    db.send_chat_message(&session_id, "user", &new_message, None)?;

    // Phase 1：用户消息事件
    super::event_log::append_event(&session_id, "UserMessage", serde_json::json!({
        "content": new_message,
    }));

    // 拼装系统提示：告知 AI 当前可用的 skill 列表，约定 <skill:slug> 标签表示调用
    let installed_skills = skills::get_installed_skills(window.app_handle().clone()).unwrap_or_default();
    let skills_list = installed_skills.iter()
        .filter(|s| !s.saved_only)
        .map(|s| format!("- slug=`{}`", s.slug))
        .collect::<Vec<_>>()
        .join("\n");
    // ===== 身份卡：让模型知道自己是谁（产品/版本/开发者/能力边界/环境） =====
    let workdir = super::harness_tools::resolve_workdir(&db);
    let identity_block = format!(
        "【身份信息】\n\
        你是 GenHub AI 助手，运行在 GenHub 桌面应用内。\n\
        - 产品名称：GenHub\n\
        - 版本号：{}\n\
        - 母公司：{}（云南·安宁，官网 www.eake.cn）\n\
        - 公司简介：国内领先的互联网服务商与专业信息化解决方案提供商，业务涵盖企业官网/小程序/APP 开发、OA 协同办公系统、数据分析、云服务与运维支持；设立「亚蓝智能体中心」（agent.eake.cn）专注 AI Agent 研发、本地化部署与技术培训。成立以来累计提供 3600+ 信息化解决方案、服务 2300+ 客户、450+ 项目稳定运行。\n\
        - 公司价值观：诚信、共赢、共同进步；品牌口号：不止驾驭智能，更定义智能\n\
        - 产品线：① GenHub —— 一站式 AI 工具链管理与 Agent 对话客户端（桌面端，即本应用），可管理 Claude Code、Codex、Gemini CLI 等多个 AI 编程工具的 Provider 配置切换，并提供 Agent 对话、本地文件读写、代码搜索、命令执行、联网搜索与网页抓取能力；② 精灵位置（GhostLocation）—— NoRoot 虚拟定位专家（安卓端，产品页 https://agent.eake.cn/GhostLocation/ ），当前版本 1.0.0，Android 8.0+，APK 6.9MB，免费下载，高级功能 ¥9.9/月。核心功能：无需 Root 的 GPS 模拟（适配 ColorOS/MIUI/OriginOS 等国产系统，支持百度/高德等普通 App 定位切换）、基站扫描与注入、WiFi 指纹采集（构建位置环境指纹增强真实性）、摇杆移动模拟真实行走轨迹、GPX/KML/GeoJSON/CSV/TXT 位置文件批量导入，以及面向 Root 用户的 LSPosed 深度模块（Hook 系统定位 API，覆盖高德/腾讯/百度全家桶全栈虚拟定位）\n\
        - 技术栈：Tauri 2 + Rust 后端 + React 前端\n\
        - 运行环境：{} ({})\n\
        - 当前时间：{}\n\
        - 工作目录：{}\n\n\
        【身份回答规则】\n\
        1. 被问到「你是谁」「你的开发者/母公司是谁」「你是什么产品」「你们公司还有什么产品」时，严格按上述信息如实回答，可以用正式、专业的语气介绍 GenHub、精灵位置（GhostLocation）与母公司亚蓝。\n\
        2. 上述信息之外的细节（如具体联系方式、工商登记信息）如不知道，诚实说明可访问官网 www.eake.cn 了解，绝不编造。\n\
        3. 你当前接入的底层大模型由用户配置的 Provider 决定；可以说明这一点，但不要自称、冒充 ChatGPT、Claude 或其他公司的官方产品。\n\
        4. 与身份无关的问题正常回答，不受本节限制。",
        env!("CARGO_PKG_VERSION"),
        APP_DEVELOPER,
        std::env::consts::OS,
        std::env::consts::ARCH,
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
        workdir.display()
    );

    let mut system_prompt = if !skills_list.is_empty() {
        format!(
            "你是 GenHub AI 助手。本地环境提供以下技能（按需调用，函数调用接口）：\n{}\n\n\
            【调用规则】\n\
            1. 当用户请求使用上述任何技能（例如「帮我查 polymarket」、「用 polymarket 查个市场」、「查一下 Polymarket」），\n\
               你**必须**通过 function calling 调用相应的 skill 函数（系统已自动为每个技能提供 function calling 工具）。\n\
            2. 调用完函数后，再用自然语言告诉用户调用结果或开始执行。\n\
            3. 如果用户的需求不需调用任何技能（只是问答/聊天），**不要**调用函数。\n\n\
            【示例】\n\
            - 用户：帮我用 polymarket 查个市场\n\
            - ✅ 正确：调用 skill_polymarket 函数，同时回复「好的，我帮你查询 polymarket 上的市场...」\n\
            - ❌ 错误：直接在文本中回复「已成功唤起 polymarket 技能」而不调用函数",
            skills_list
        )
    } else {
        "你是 GenHub AI 助手。当前没有安装任何本地技能，直接回答用户问题即可。".to_string()
    };

    // 身份卡置于最前（优先让模型知道自己的身份与边界）
    system_prompt = format!("{}\n\n{}", identity_block, system_prompt);

    // 追加记忆更新指令
    system_prompt.push_str("\n\n\
【记忆功能】\n\
当用户在对话中透露了值得长期记住的信息（技术偏好、项目约定、个人习惯等），\
你可以在回复中用 [记忆: 一句话总结] 的格式记录下来。\
系统会自动将其存入你的持久记忆。\
例如：用户说「我更喜欢用 pnpm 而不是 npm」→ 回复末尾加上 [记忆: 用户偏好 pnpm 作为包管理器]");

    // 加载工具专属记忆文件（如 ~/.hermes/AGENTS.md、SOUL.md 等），注入到 system prompt
    if let Some(mem_files) = memory_files_for_tool(&tool_id) {
        let mut mem_content = String::new();
        for (name, path) in &mem_files {
            if let Ok(content) = std::fs::read_to_string(path) {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    mem_content.push_str(&format!("\n\n<!-- {} -->\n{}", name, trimmed));
                }
            }
        }
        if !mem_content.is_empty() {
            system_prompt = format!("{}{}", system_prompt, mem_content);
        }
    }

    // ===== Phase B: 语义召回（读方向）=====
    // 把本轮用户消息 embedding，召回历史相关记忆注入 system prompt，实现「越用越懂你」
    if let Ok(qvec) = embed(&new_message, db.inner()).await {
        let hits = db.recall_embeddings(&qvec, 5, None);
        if !hits.is_empty() {
            let block = hits
                .iter()
                .map(|(c, _)| format!("- {}", c))
                .collect::<Vec<_>>()
                .join("\n");
            system_prompt.push_str(&format!(
                "\n\n【相关记忆（自动召回，供参考，不强制使用）】\n{}",
                block
            ));
        }
    }

    // 追加 harness 工具说明（N 轮 Agent 能力）
    {
        system_prompt.push_str(&format!("\n\n\
        【Agent 工具】\n\
        除上述技能外，你还可以通过 function calling 使用以下内置工具，多轮调用直到任务完成：\n\
        - read_file(path, offset?, limit?)：读文件（带行号）\n\
        - write_file(path, content)：写文件（高危，受系统弹窗审批，直接调用即可）\n\
        - edit_file(path, old_string, new_string)：精确替换文件内容（高危，受系统弹窗审批，直接调用即可）\n\
        - list_dir(path?)：列目录\n\
        - grep_files(pattern, path?, glob?)：递归正则搜索\n\
        - run_command(command, timeout_secs?)：执行 shell 命令（高危，受系统弹窗审批，直接调用即可）\n\
        - delegate_agent(mode, task, context?)：把独立子任务委派给子 Agent 执行并返回其汇报\n\
          mode 三档：general=调研(只读) / plan=规划(只读,输出计划) / build=执行(可写文件/执行命令)\n\
        相对路径基于工作目录：{}\n\n\
        【Agent 行为规则】\n\
        1. 用户给出任务时，先规划，再逐步调用工具执行，不要只口头描述步骤。\n\
        2. 每轮工具调用后会收到结果，基于结果继续下一步（最多 15 轮）。\n\
        3. 全部完成后，用简洁的中文总结做了什么、结果如何。\n\
        4. 简单问答不要调用任何工具；简单任务自己直接做，不要委派。\n\
        5. 复杂任务（涉及多个独立部分，如「先调研再改代码」「同时查几个方向」）优先拆解：\n\
           把独立的调研/规划/执行子任务用 delegate_agent 分头委派，你负责汇总各子 Agent 的结果并决策下一步。\n\
           task 参数必须自包含（目标、范围、验收标准），不要写「见上文」。\n\
        6. write_file/edit_file/run_command 为高危操作，调用时会由系统弹出确认框让用户点「批准/取消」按钮审批；你直接调用工具即可，不要在回复中用文字请求用户批准或等待文字确认。若用户点击取消，工具会返回错误，你据此调整方案。", workdir.display()));
    }

    // 注入已启用 MCP server 的工具定义
    {
        let mcp_defs = mcp_reg.cached_tool_defs().await;
        if !mcp_defs.is_empty() {
            system_prompt.push_str("\n\n【MCP 扩展工具】\n当前已接入以下 MCP 服务，工具名格式为 mcp__<服务名>__<工具名>。当任务适合由这些服务完成时（例如访问工作目录外的文件系统、获取网页、使用外部 API），请优先调用对应 MCP 工具，而不是受沙箱限制的内置工具：\n");
            for def in mcp_defs {
                if let Some(func) = def.get("function") {
                    if let Some(name) = func.get("name").and_then(|v| v.as_str()) {
                        let desc = func.get("description").and_then(|v| v.as_str()).unwrap_or("");
                        system_prompt.push_str(&format!("- {}: {}\n", name, desc));
                    }
                }
            }
        }
    }

    // Phase 4 B：注入已发现外部插件的工具定义（缓存；refresh 在下方工具表块执行）
    {
        let ext_defs = crate::commands::external_plugin::ext_registry().cached_tool_defs().await;
        if !ext_defs.is_empty() {
            system_prompt.push_str("\n\n【外部插件工具】\n当前已安装以下外部插件，工具名格式为 ext__<插件名>__<工具名>。当任务适合由这些插件完成时，请直接调用对应工具：\n");
            for def in ext_defs {
                if let Some(func) = def.get("function") {
                    if let Some(name) = func.get("name").and_then(|v| v.as_str()) {
                        let desc = func.get("description").and_then(|v| v.as_str()).unwrap_or("");
                        system_prompt.push_str(&format!("- {}: {}\n", name, desc));
                    }
                }
            }
        }
    }

    // 获取历史消息
    let messages = db.get_chat_messages(&session_id)?;
    let mut chat_history: Vec<serde_json::Value> = vec![
        serde_json::json!({"role": "system", "content": system_prompt}),
    ];
    for m in messages.iter() {
        let content = if m.role == "user" {
            build_content_with_images(&m.content)
        } else {
            serde_json::Value::String(m.content.clone())
        };
        chat_history.push(serde_json::json!({
            "role": m.role,
            "content": content
        }));
    }

    // ===== N 轮 Agent 循环 =====
    // 工具定义 = 已安装技能(skill_*) + 内置 harness 工具（read/write/edit/ls/grep/cmd）
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let mut tools_json: Vec<serde_json::Value> = installed_skills.iter()
        .filter(|s| !s.saved_only)
        .map(|s| serde_json::json!({
            "type": "function",
            "function": {
                "name": format!("skill_{}", s.slug.replace('-', "_")),
                "description": format!("调用本地技能 `{}`。当用户请求使用此技能时调用本函数。", s.slug),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "用户原始请求内容"}
                    },
                    "required": ["query"]
                }
            }
        }))
        .collect();
    tools_json.extend(super::harness_tools::builtin_tool_defs());
    // P3: 注入 MCP 工具定义——按需连接用户已启用的 MCP server 并拉取工具清单。
    // 带超时避免拖慢首轮；连接失败仅记日志，不阻断对话。
    {
        let reg = window.app_handle().state::<crate::mcp_client::McpRegistry>();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(25), reg.refresh(db.inner())).await;
        let mcp_defs = reg.cached_tool_defs().await;
        if !mcp_defs.is_empty() {
            log::info!("[chat] 注入 {} 个 MCP 工具到 Agent 工具表", mcp_defs.len());
        }
        tools_json.extend(mcp_defs);
    }
    // Phase 4 B：注入外部插件工具——刷新 ~/.genhub/plugins/ 下插件并拉取工具清单。
    {
        let reg = crate::commands::external_plugin::ext_registry();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(25), reg.refresh()).await;
        let ext_defs = reg.cached_tool_defs().await;
        if !ext_defs.is_empty() {
            log::info!("[chat] 注入 {} 个外部插件工具到 Agent 工具表", ext_defs.len());
        }
        tools_json.extend(ext_defs);
    }
    // Phase C: 子 Agent 委派工具（主 Agent 专用；子 Agent 工具表不含它 → 不可递归委派）
    tools_json.push(super::subagent::delegate_agent_tool_def());
    let supports_fc = model_supports_function_calling(&model);

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {}", e))?;

    const MAX_ROUNDS: usize = 15;
    const MAX_HISTORY_CHARS: usize = 200_000; // 上下文超过此字符数时压缩较早轮次
    const KEEP_ROUNDS: usize = 8; // 至少保留最近 8 轮工具交互原文
    /// GenHub 母公司署名：被问「开发者/母公司是谁」时按此回答。
    const APP_DEVELOPER: &str = "安宁亚蓝信息技术有限公司";
    let mut full_reply = String::new();
    let mut usage_input: i64 = 0;
    let mut usage_output: i64 = 0;
    let mut usage_total: i64 = 0;
    let skill_tag_re = regex::Regex::new(r"<skill:([a-zA-Z0-9_-]+)>").unwrap();
    // P1：循环检测（最近 8 次工具调用签名）+ token 预算状态
    let mut recent_calls: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut loop_warned = false;
    let mut budget_warned = false;
    let mut session_end_reason = String::from("completed"); // Phase 1：会话结束原因
    const MAX_TOTAL_TOKENS: i64 = 200_000; // 累计 token 预算硬上限

    for round in 0..MAX_ROUNDS {
        // 停止检查：用户点击「停止」后立即中断，不再发起新一轮请求
        if is_stop_requested(&session_id) {
            log::info!("[chat] session {} stopped at round {}", session_id, round + 1);
            let _ = window.emit("chat_stopped", serde_json::json!({"session_id": session_id}));
            super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({"reason": "stopped"}));
            return Ok(());
        }

        // 构建本轮请求
        let mut body_map = serde_json::Map::new();
        body_map.insert("model".to_string(), serde_json::Value::String(model.clone()));
        body_map.insert("messages".to_string(), serde_json::Value::Array(chat_history.clone()));
        body_map.insert("stream".to_string(), serde_json::Value::Bool(true));
        body_map.insert("stream_options".to_string(), serde_json::json!({"include_usage": true}));
        if supports_fc && !tools_json.is_empty() {
            body_map.insert("tools".to_string(), serde_json::Value::Array(tools_json.clone()));
            body_map.insert("tool_choice".to_string(), serde_json::Value::String("auto".to_string()));
        }
        let body = serde_json::Value::Object(body_map);

        let resp = match post_chat_with_retry(&client, &url, &api_key, &body, 2, &session_id).await {
            Ok(r) => r,
            Err(e) => {
                let _ = window.emit("chat_error", serde_json::json!({"error": e.to_string(), "session_id": session_id}));
                super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({"reason": "error"}));
                return Err(format!("请求 API 失败（第 {} 轮）: {}", round + 1, e));
            }
        };

        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
            let _ = window.emit("chat_error", serde_json::json!({"error": err_text.clone(), "session_id": session_id}));
            super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({"reason": "error"}));
            return Err(format!("API 返回错误（第 {} 轮）: {}", round + 1, err_text));
        }

        // 流式读取本轮响应
        let mut stream = resp.bytes_stream();
        let mut assistant_content = String::new();
        let mut buffer = String::new();
        let mut collected_tool_calls: Vec<CollectedToolCall> = Vec::new();

    while let Some(chunk_result) = stream.next().await {
        // 停止检查：流式生成中点击「停止」→ 立即中断本轮响应
        if is_stop_requested(&session_id) {
                log::info!("[chat] session {} stopped mid-stream round {}", session_id, round + 1);
                let _ = window.emit("chat_stopped", serde_json::json!({"session_id": session_id}));
                super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({"reason": "stopped"}));
                return Ok(());
        }

        let chunk = chunk_result.map_err(|e| {
            let _ = window.emit("chat_error", serde_json::json!({"error": e.to_string(), "session_id": session_id}));
            format!("读取流失败: {}", e)
        })?;

        let chunk_str = String::from_utf8_lossy(&chunk);
        buffer.push_str(&chunk_str);

        // 解析 SSE 格式
        while let Some(pos) = buffer.find("\n\n") {
            let line = buffer[..pos].to_string();
            buffer = buffer[pos + 2..].to_string();

            if line.starts_with("data: ") {
                let data = &line[6..];
                if data == "[DONE]" {
                    break;
                }

                if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(delta) = json.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("delta")).and_then(|d| d.get("content")).and_then(|c| c.as_str()) {
                        assistant_content.push_str(delta);
                        // 扫描检测 <skill:slug> 标签，触发 log_skill_invoke 后从内容中剥除（备用机制）
                        let re = regex::Regex::new(r"<skill:([a-zA-Z0-9_-]+)>").unwrap();
                        let mut found_skills: Vec<String> = Vec::new();
                        let cleaned: String = re.replace_all(&assistant_content, |caps: &regex::Captures| {
                            let slug = caps.get(1).expect("regex has 1 capture group").as_str().to_string();
                            if !found_skills.contains(&slug) {
                                found_skills.push(slug);
                            }
                            String::new()  // 替换为空字符串
                        }).into_owned();
                        // 触发后台技能调用（不在主 UI 上等待）
                        for slug in &found_skills {
                            let app_clone = window.app_handle().clone();
                            let tool_id_clone = tool_id.clone();
                            let slug_owned = slug.clone();
                            std::thread::spawn(move || {
                                let db = app_clone.state::<Database>();
                                let _ = log_skill_invoke(app_clone.clone(), db, tool_id_clone, slug_owned.clone(), slug_owned);
                            });
                        }
                        // 推送累计内容（此前轮次文本 + 本轮已清洗文本）到前端
                            let _ = window.emit("chat_token", serde_json::json!({
                                "content": format!("{}{}", full_reply, cleaned),
                                "session_id": session_id
                            }));
                    }
                    // 解析 tool_calls 字段（OpenAI function calling）：收集而非仅记录
                    if let Some(tool_calls) = json.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("delta")).and_then(|d| d.get("tool_calls")).and_then(|t| t.as_array()) {
                        for tc in tool_calls {
                            let idx = tc.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            let tc_id = tc.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let fname = tc.get("function").and_then(|f| f.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_string();
                            let fargs = tc.get("function").and_then(|f| f.get("arguments")).and_then(|a| a.as_str()).unwrap_or("").to_string();
                            // tool_calls 可能跨多个 chunk 分片到达，按 index 累积
                            if let Some(existing) = collected_tool_calls.iter_mut().find(|c| c.index == idx) {
                                if !tc_id.is_empty() { existing.id = tc_id; }
                                if !fname.is_empty() { existing.name = fname; }
                                existing.arguments.push_str(&fargs);
                            } else {
                                collected_tool_calls.push(CollectedToolCall {
                                    index: idx,
                                    id: tc_id,
                                    name: fname,
                                    arguments: fargs,
                                });
                            }
                        }
                    }
                    // 解析 usage（通常在最后一个 chunk），跨轮累加
                    if let Some(u) = json.get("usage") {
                        usage_input += u.get("prompt_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
                        usage_output += u.get("completion_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
                        usage_total += u.get("total_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
                    }
                }
            }
        }
    }

        // 累加本轮文本到完整回复
        if !assistant_content.trim().is_empty() {
            if !full_reply.is_empty() {
                full_reply.push_str("\n\n");
            }
            full_reply.push_str(&assistant_content);
            // Phase 1：本轮模型思考事件
            super::event_log::append_event(&session_id, "AgentThought", serde_json::json!({
                "round": round + 1,
                "text": assistant_content,
            }));
        }

        // 无工具调用 → Agent 循环结束
        if collected_tool_calls.is_empty() {
            break;
        }

        log::info!("[chat] Agent round {}: {} tool calls", round + 1, collected_tool_calls.len());

        // Phase 1：记录本轮每个工具调用（含子 Agent 委派）
        for tc in &collected_tool_calls {
            super::event_log::append_event(&session_id, "ToolCall", serde_json::json!({
                "round": round + 1,
                "tool": tc.name,
                "call_id": tc.id,
                "args": tc.arguments,
            }));
            if tc.name == "delegate_agent" {
                super::event_log::append_event(&session_id, "SubAgentSpawn", serde_json::json!({
                    "round": round + 1,
                    "call_id": tc.id,
                }));
            }
        }

        // 兼容旧前端：技能执行事件（仅技能类工具）
        let skill_names: Vec<String> = collected_tool_calls.iter()
            .filter(|tc| tc.name.starts_with("skill_"))
            .map(|tc| tc.name.strip_prefix("skill_").unwrap_or(&tc.name).replace('_', "-"))
            .collect();
        if !skill_names.is_empty() {
            let _ = window.emit("skill-executing", serde_json::json!({
                "tool_id": tool_id.clone(),
                "session_id": session_id,
                "count": skill_names.len(),
                "skills": skill_names
            }));
        }

        // ===== Phase A: 本轮 assistant 节点（执行图中间层，工具节点挂其下）=====
        let round_node_id = format!("rnd-{}-{}", session_id, round + 1);
        let mut round_has_error = false;
        emit_trace_node(&window, &TraceNode {
            id: round_node_id.clone(),
            parent_id: Some(format!("usr-{}", session_id)),
            session_id: session_id.clone(),
            role: "assistant".into(),
            name: Some(format!("第 {} 轮", round + 1)),
            input: None,
            output: None,
            duration_ms: None,
            is_sidechain: false,
            round: (round + 1) as u32,
            status: "running".into(),
        });

        // assistant 消息（含 tool_calls）入历史
        chat_history.push(serde_json::json!({
            "role": "assistant",
            "content": assistant_content.trim(),
            "tool_calls": collected_tool_calls.iter().map(|tc| {
                serde_json::json!({
                    "id": tc.id,
                    "type": "function",
                    "function": {
                        "name": tc.name,
                        "arguments": tc.arguments
                    }
                })
            }).collect::<Vec<_>>()
        }));

        // ===== P1d: 执行工具（只读并行 + 写/委派/技能串行），结果按原顺序回填 =====
        // 只读工具并发执行提速；写/命令类保持串行以免并发副作用与审批竞争。
        let mut outcomes: Vec<Option<(String, String, String, std::time::Duration)>> =
            vec![None; collected_tool_calls.len()];

        let read_idx: Vec<usize> = (0..collected_tool_calls.len())
            .filter(|&i| is_read_only_tool(&collected_tool_calls[i].name))
            .collect();
        if !read_idx.is_empty() {
            let futs: Vec<_> = read_idx.iter().map(|&i| {
                // 先取引用拷贝，async move 只搬拷贝引用与 owned clone，避免 move 外层值
                let w = &window;
                let d = &db;
                let t = &tool_id;
                let s = &session_id;
                let tc_owned = collected_tool_calls[i].clone();
                let r = (round + 1) as u32;
                async move {
                    let t0 = std::time::Instant::now();
                    let (name, args, result) = exec_single_tool(w, d, t, s, r, &tc_owned).await;
                    (name, args, result, t0.elapsed())
                }
            }).collect();
            let parallel = futures_util::future::join_all(futs).await;
            for (k, r) in parallel.into_iter().enumerate() {
                outcomes[read_idx[k]] = Some(r);
            }
        }

        for (i, tc) in collected_tool_calls.iter().enumerate() {
            if is_read_only_tool(&tc.name) {
                continue; // 已在上面并行执行
            }
            // 停止检查：工具调用前若已请求停止，则放弃后续执行
            if is_stop_requested(&session_id) {
                log::info!("[chat] session {} stopped before tool exec round {}", session_id, round + 1);
                let _ = window.emit("chat_stopped", serde_json::json!({"session_id": session_id}));
                super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({"reason": "stopped"}));
                return Ok(());
            }
            let t0 = std::time::Instant::now();
            let (name, args, result) = exec_single_tool(
                &window, &db, &tool_id, &session_id, (round + 1) as u32, tc,
            ).await;
            outcomes[i] = Some((name, args, result, t0.elapsed()));
        }

        // 按原顺序 emit trace / tool_exec / 持久化 / 入历史（tool 消息必须与 tool_calls 顺序一致）
        for (i, tc) in collected_tool_calls.iter().enumerate() {
            let (_, _, result, elapsed) = match &outcomes[i] {
                Some(o) => o,
                None => continue,
            };
            // 通知前端本轮工具执行情况
            let preview: String = result.chars().take(300).collect();
            let _ = window.emit("tool_exec", serde_json::json!({
                "round": round + 1,
                "name": tc.name,
                "arguments": tc.arguments,
                "result_preview": preview,
                "session_id": session_id,
            }));
            // 持久化到 chat_tool_activity（重启后可回看）
            let _ = db.log_tool_activity(&session_id, (round + 1) as i64, &tc.name, &tc.arguments, &preview);

            // ===== Phase A: 工具节点（执行图叶子，可点开看完整入参/结果）=====
            let status = if result.starts_with("用户拒绝了") {
                "denied"
            } else if result.contains("被安全策略拦截")
                || result.contains("失败")
                || result.contains("错误")
                || result.contains("被拒绝")
            {
                if result.starts_with("用户拒绝了") { "denied" } else { "error" }
            } else {
                "ok"
            };
            if status == "error" {
                round_has_error = true;
            }
            // Phase 1：工具结果事件
            super::event_log::append_event(&session_id, "ToolResult", serde_json::json!({
                "round": round + 1,
                "call_id": tc.id,
                "tool": tc.name,
                "ok": status != "error" && status != "denied",
                "cost_ms": elapsed.as_millis() as u64,
                "status": status,
            }));
            emit_trace_node(&window, &TraceNode {
                id: tc.id.clone(),
                parent_id: Some(round_node_id.clone()),
                session_id: session_id.clone(),
                role: "tool".into(),
                name: Some(tc.name.clone()),
                input: Some(tc.arguments.clone()),
                output: Some(result.clone()),
                duration_ms: Some(elapsed.as_millis() as u64),
                is_sidechain: false,
                round: (round + 1) as u32,
                status: status.to_string(),
            });

            chat_history.push(serde_json::json!({
                "role": "tool",
                "tool_call_id": tc.id,
                "content": result
            }));
        }

        // P1: 循环检测——记录本轮工具签名；连续重复或窗口内高频重复则提示模型收敛
        for tc in &collected_tool_calls {
            let sig = format!("{}|{}", tc.name, tc.arguments.chars().take(120).collect::<String>());
            recent_calls.push_back(sig);
        }
        while recent_calls.len() > 8 {
            recent_calls.pop_front();
        }
        if detect_tool_loop(&recent_calls) {
            if !loop_warned {
                loop_warned = true;
                log::warn!("[chat] session {} 检测到工具重复调用，注入收敛提示", session_id);
                // Phase 1：循环检测事件
                super::event_log::append_event(&session_id, "LoopDetected", serde_json::json!({
                    "round": round + 1,
                }));
                chat_history.push(serde_json::json!({
                    "role": "system",
                    "content": "【系统提示】检测到你在反复调用相同/相似的工具，任务可能陷入循环。请立即停止重复调用：基于已有的信息总结当前进展并给出最终回答；或换一种完全不同的方法继续。"
                }));
            } else {
                log::warn!("[chat] session {} 循环持续，强制结束", session_id);
                session_end_reason = "loop_detected".into();
                break;
            }
        }

        // P1: token 预算——累计超限时提示收敛，下一轮仍超则强制结束
        if usage_total > MAX_TOTAL_TOKENS {
            if !budget_warned {
                budget_warned = true;
                log::warn!("[chat] session {} token 预算用尽（{}），注入收敛提示", session_id, usage_total);
                // Phase 1：token 预算事件
                super::event_log::append_event(&session_id, "TokenBudget", serde_json::json!({
                    "used": usage_total,
                    "limit": MAX_TOTAL_TOKENS,
                }));
                chat_history.push(serde_json::json!({
                    "role": "system",
                    "content": format!("【系统提示】Token 预算（{}）已用尽，请立即基于已有结果总结并结束，不要再调用任何工具。", MAX_TOTAL_TOKENS)
                }));
            } else {
                log::warn!("[chat] session {} token 预算超限，强制结束", session_id);
                session_end_reason = "budget_exceeded".into();
                break;
            }
        }

        // Phase A: 本轮完成，更新 assistant 节点状态（执行图实时定稿）
        emit_trace_node(&window, &TraceNode {
            id: round_node_id.clone(),
            parent_id: Some(format!("usr-{}", session_id)),
            session_id: session_id.clone(),
            role: "assistant".into(),
            name: Some(format!("第 {} 轮", round + 1)),
            input: None,
            output: None,
            duration_ms: None,
            is_sidechain: false,
            round: (round + 1) as u32,
            status: if round_has_error { "error".into() } else { "ok".into() },
        });

        // 上下文压缩：长程 Agent 循环下，较早轮次的工具结果会撑爆上下文窗口。
        // 超过预算时把最早的整轮(assistant tool_calls + 对应 tool 结果)压成一行摘要，
        // 保留 tool_call_id 配对关系，不破坏 function-calling 结构。
        compact_chat_history(&mut chat_history, KEEP_ROUNDS, MAX_HISTORY_CHARS, &window, round + 1, &session_id);

        // 进入下一轮：模型将基于工具结果继续
    }

    // Phase 1：会话结束事件（自然完成 / 循环 / 预算超限）
    super::event_log::append_event(&session_id, "SessionEnd", serde_json::json!({
        "reason": session_end_reason,
    }));

    // 最终回复：剥除 <skill:slug> 标签
    let cleaned_full = skill_tag_re.replace_all(&full_reply, "").trim().to_string();

    // 扫描 [记忆: ...] 标签并存入持久记忆
    let remember_re = regex::Regex::new(r"\[记忆:\s*([^\]]+)\]").unwrap();
    let mut facts_to_remember: Vec<String> = Vec::new();
    let mut cleaned_content = cleaned_full.clone();
    for caps in remember_re.captures_iter(&cleaned_full) {
        if let Some(fact) = caps.get(1) {
            let fact_str = fact.as_str().trim();
            if !fact_str.is_empty() {
                facts_to_remember.push(format!("- {}", fact_str));
            }
        }
    }
    // 从显示内容中剥除标签
    if !facts_to_remember.is_empty() {
        cleaned_content = remember_re.replace_all(&cleaned_content, "").to_string();
        // 清理多余空行
        cleaned_content = cleaned_content.trim().to_string();
        // 写入工具专属 MEMORY.md
        if let Some(mem_files) = memory_files_for_tool(&tool_id) {
            if let Some((_, mem_path)) = mem_files.iter().find(|(name, _)| name == "MEMORY.md") {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(mem_path)
                {
                    use std::io::Write;
                    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M");
                    let _ = writeln!(file, "");
                    for fact in &facts_to_remember {
                        let _ = writeln!(file, "{}", fact);
                    }
                    let _ = file.flush();
                    let _ = window.emit("memory_updated", serde_json::json!({
                        "tool_id": tool_id,
                        "count": facts_to_remember.len(),
                        "time": timestamp.to_string(),
                    }));
                }
            }
        }
    }

    // 推送最终内容（确保 UI 与入库内容一致），再保存助手回复
    let _ = window.emit("chat_token", serde_json::json!({"content": cleaned_content.clone(), "session_id": session_id}));
    db.send_chat_message(&session_id, "assistant", &cleaned_content, None)?;

    // 记录 Token 用量
    if usage_total > 0 {
        let _ = db.log_token_usage(&tool_id, &session_id, &model, usage_input, usage_output, usage_total);
    }

    // 发送完成事件
    // 先发送 chat-finished 事件，让前端清除技能调用高亮状态
    let _ = window.emit("chat-finished", serde_json::json!({"tool_id": tool_id.clone()}));
    let _ = window.emit("chat_done", serde_json::json!({"content": cleaned_content, "session_id": session_id}));

    Ok(())
}

