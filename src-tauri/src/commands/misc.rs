// GenHub Account, Workspace, Cron commands
use crate::db::{self, Database};
use crate::code_runner;
use crate::cron_scheduler;
use serde_json;

// ===== GenHub 亚蓝账户 =====
#[tauri::command]
pub fn genhub_login(username: String, password: String) -> Result<String, String> {
    use std::io::Read;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build().map_err(|e| e.to_string())?;
    let payload = serde_json::json!({"username": username, "password": password});
    let mut resp = client.post("https://agent.eake.cn/wp-json/ylan/v1/login")
        .json(&payload)
        .send()
        .map_err(|e| format!("登录请求失败: {}", e))?;
    let mut body = String::new();
    resp.read_to_string(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}

#[tauri::command]
pub fn genhub_report_usage(report_token: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    use std::io::Read;
    let (total_in, total_out, total, by_tool) = db.get_aggregated_usage()?;
    let by_tool_obj: serde_json::Map<String, serde_json::Value> = by_tool.into_iter()
        .map(|(k, v)| (k, serde_json::json!(v)))
        .collect();
    let payload = serde_json::json!({
        "report_token": report_token,
        "total_in": total_in,
        "total_out": total_out,
        "total": total,
        "by_tool": serde_json::Value::Object(by_tool_obj),
        "last_active": chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    });
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build().map_err(|e| e.to_string())?;
    let mut resp = client.post("https://agent.eake.cn/wp-json/ylan/v1/report-usage")
        .json(&payload)
        .send()
        .map_err(|e| format!("上报请求失败: {}", e))?;
    let mut body = String::new();
    resp.read_to_string(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}

// ===== Workspace 目录选择 =====
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn pick_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::FilePath;
    let result = app.dialog().file().blocking_pick_folder();
    Ok(result.map(|p| match p {
        FilePath::Path(path) => path.to_string_lossy().to_string(),
        FilePath::Url(url) => url.to_file_path().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| url.to_string()),
    }))
}

#[tauri::command]
pub fn read_file_content(path: String) -> Result<String, String> {
    use std::fs;
    fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn write_file_content(path: String, content: String) -> Result<(), String> {
    use std::fs;
    fs::write(&path, &content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_workspace_dir_config(db: tauri::State<'_, Database>) -> Result<String, String> {
    // 从数据库读取配置的 workspace，没有则返回默认
    match db.get_setting("workspace_dir") {
        Ok(Some(dir)) => Ok(dir),
        _ => code_runner::get_workspace_dir(),
    }
}

#[tauri::command]
pub fn set_workspace_dir(db: tauri::State<'_, Database>, dir: String) -> Result<(), String> {
    db.set_setting("workspace_dir", &dir)
        .map_err(|e| format!("保存失败: {}", e))
}

#[derive(serde::Serialize)]
pub struct DirEntry {
    name: String,
    is_dir: bool,
    is_file: bool,
}

#[tauri::command]
pub fn read_dir_entries(dir: String) -> Result<Vec<DirEntry>, String> {
    use std::fs;
    let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    // 排除构建生成的目录
    let exclude_dirs = [".fingerprint", ".cargo", ".rustc_info.json"];
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        // 跳过隐藏文件和构建目录
        if name.starts_with('.') || exclude_dirs.contains(&name.as_str()) {
            continue;
        }
        result.push(DirEntry {
            name,
            is_dir: metadata.is_dir(),
            is_file: metadata.is_file(),
        });
    }
    // 文件夹在前，文件在后，按名称排序
    result.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });
    Ok(result)
}


// ============ 定时任务 (cron) 命令 ============
#[tauri::command]
pub fn get_cron_jobs(tool_id: String, db: tauri::State<'_, Database>) -> Result<Vec<db::CronJob>, String> {
    db.get_cron_jobs(&tool_id)
}

#[tauri::command]
pub fn add_cron_job(
    id: String,
    tool_id: String,
    name: String,
    cron_expr: String,
    message: String,
    app: tauri::AppHandle,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs() as i64;
    let job = db::CronJob {
        id: id.clone(),
        tool_id: tool_id.clone(),
        name,
        cron_expr: cron_expr.clone(),
        message: message.clone(),
        enabled: true,
        created_at: now,
        last_run: None,
        next_run: None,
    };
    db.add_cron_job(&job)?;
    if let Some(scheduler) = cron_scheduler::get_scheduler() {
        scheduler.start_job(job, app);
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_cron_job(job_id: String, enabled: bool, app: tauri::AppHandle, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.toggle_cron_job(&job_id, enabled)?;
    if let Some(scheduler) = cron_scheduler::get_scheduler() {
        if enabled {
            let job = db.get_cron_jobs(&"".to_string())
                .ok()
                .and_then(|jobs| jobs.into_iter().find(|j| j.id == job_id));
            if let Some(job) = job {
                scheduler.start_job(job, app);
            }
        } else {
            scheduler.stop_job(&job_id);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn delete_cron_job(job_id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_cron_job(&job_id)?;
    if let Some(scheduler) = cron_scheduler::get_scheduler() {
        scheduler.stop_job(&job_id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::memory::memory_files_for_tool;

    #[test]
    fn test_memory_files_for_hermes() {
        let files = memory_files_for_tool("hermes-agent");
        assert!(files.is_some(), "hermes-agent 应返回记忆文件列表");
        let files = files.unwrap();
        assert!(!files.is_empty(), "hermes-agent 至少应有 SOUL.md");

        for (name, path_str) in &files {
            match std::fs::read_to_string(path_str) {
                Ok(content) => assert!(!content.trim().is_empty(), "文件 {} 内容不应为空", name),
                Err(_) => eprintln!("[test] 跳过缺失的记忆文件（环境无 fixture）: {} ({})", name, path_str),
            }
        }
    }

    #[test]
    fn test_memory_files_for_unknown_tool() {
        assert!(memory_files_for_tool("nonexistent-tool").is_none(),
            "未知工具应返回 None");
    }

    #[test]
    fn test_memory_files_loading_logic() {
        // 模拟 stream_chat 中的加载逻辑
        let tool_id = "hermes-agent";
        let mem_files = memory_files_for_tool(tool_id)
            .expect("hermes-agent 应有记忆文件");

        let mut mem_content = String::new();
        for (name, path) in &mem_files {
            if let Ok(content) = std::fs::read_to_string(path) {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    mem_content.push_str(&format!("\n\n<!-- {} -->\n{}", name, trimmed));
                }
            }
        }

        assert!(!mem_content.is_empty(), "加载后的内容不应为空");
        assert!(mem_content.contains("AGENTS.md"), "应包含 AGENTS.md");
        assert!(mem_content.contains("SOUL.md"), "应包含 SOUL.md");
        assert!(mem_content.contains("MEMORY.md"), "应包含 MEMORY.md");
        assert!(mem_content.contains("Hermes"), "应包含 Hermes 相关内容");
    }
}

// ============== 首次启动环境检测 ==============

#[derive(serde::Serialize)]
pub struct InstallEnv {
    pub webview2: String,         // "ok" | "missing" | "unknown"
    pub admin: bool,
    pub install_path: String,
    pub disk_free_mb: u64,
}

#[tauri::command]
pub fn check_install_env(app: tauri::AppHandle) -> Result<InstallEnv, String> {
    use std::path::Path;
    // 1. WebView2 检测：尝试从注册表读 HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
    #[cfg(windows)]
    let webview2 = check_webview2();
    #[cfg(not(windows))]
    let webview2 = "unknown".to_string();

    // 2. 管理员权限
    #[cfg(windows)]
    let admin = is_admin();
    #[cfg(not(windows))]
    let admin = false;

    // 3. 安装目录（current_exe 父目录）
    let install_path = std::env::current_exe()
        .map(|p| p.parent().map(|pp| pp.to_string_lossy().to_string()).unwrap_or_default())
        .unwrap_or_default();

    // 4. 磁盘剩余空间（用 temp 目录所在盘）
    let disk_free_mb = estimate_disk_free_mb();

    Ok(InstallEnv { webview2, admin, install_path, disk_free_mb })
}

#[cfg(windows)]
fn check_webview2() -> String {
    // 用 reg 命令查 WebView2 Runtime（避免引入 winreg crate）
    let paths = [
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];
    for p in paths.iter() {
        let out = std::process::Command::new("reg")
            .args(["query", p, "/v", "pv"])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout);
                if s.contains("pv") && s.contains("REG_SZ") {
                    return "ok".to_string();
                }
            }
        }
    }
    "missing".to_string()
}

#[cfg(windows)]
fn is_admin() -> bool {
    // net session 命令需要管理员权限，能跑成功就是 admin
    let out = std::process::Command::new("net")
        .arg("session")
        .output();
    match out {
        Ok(o) => o.status.success(),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn estimate_disk_free_mb() -> u64 {
    // 取 temp 盘符，跑 dir /-c 解析 Available bytes
    let temp = std::env::temp_dir();
    let drive = temp.to_str().and_then(|s| s.chars().next()).unwrap_or('C');
    let drive_str = format!("{}:\\", drive);
    let out = std::process::Command::new("cmd")
        .args(["/C", &format!("dir /-c \"{}\" 2>nul | findstr \"bytes free\"", drive_str)])
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        // 输出形如："              1 Dir(s)  123,456,789,012 bytes free"
        if let Some(idx) = s.find("bytes free") {
            let before = &s[..idx];
            let digits: String = before.chars().rev().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == ' ').collect::<String>()
                .chars().rev().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u64>() {
                return n / 1024 / 1024;
            }
        }
    }
    0
}

#[cfg(not(windows))]
fn estimate_disk_free_mb() -> u64 {
    0
}
