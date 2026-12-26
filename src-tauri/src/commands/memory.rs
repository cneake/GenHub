// Memory Files, Screen Capture, Skill ZIP, Binary Parser
use crate::db::Database;
use crate::skills;
use crate::binary_parser;
use tauri::Manager;
use serde_json;
use reqwest;

// ===== Memory Files =====

/// 记忆文件信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MemoryFile {
    name: String,
    path: String,
    content: String,
    modified: String,
    size: usize,
}

/// 各工具的记忆文件路径映射
pub fn memory_files_for_tool(tool_id: &str) -> Option<Vec<(String, String)>> {
    let home = dirs::home_dir()?;
    match tool_id {
        "claude-code" => Some(vec![
            ("CLAUDE.md".into(), home.join("CLAUDE.md").to_string_lossy().into()),
            ("MEMORY.md".into(), home.join(".claude").join("MEMORY.md").to_string_lossy().into()),
        ]),
        "openclaw" => Some(vec![
            ("AGENTS.md".into(), home.join(".openclaw").join("AGENTS.md").to_string_lossy().into()),
            ("SOUL.md".into(), home.join(".openclaw").join("SOUL.md").to_string_lossy().into()),
            ("MEMORY.md".into(), home.join(".openclaw").join("MEMORY.md").to_string_lossy().into()),
            ("USER.md".into(), home.join(".openclaw").join("USER.md").to_string_lossy().into()),
            ("TOOLS.md".into(), home.join(".openclaw").join("TOOLS.md").to_string_lossy().into()),
        ]),
        "hermes-agent" => Some(vec![
            ("AGENTS.md".into(), home.join(".hermes").join("AGENTS.md").to_string_lossy().into()),
            ("SOUL.md".into(), home.join(".hermes").join("SOUL.md").to_string_lossy().into()),
            ("MEMORY.md".into(), home.join(".hermes").join("MEMORY.md").to_string_lossy().into()),
            ("USER.md".into(), home.join(".hermes").join("USER.md").to_string_lossy().into()),
        ]),
        _ => None,
    }
}

#[tauri::command]
pub fn get_memory_files(tool_id: String) -> Result<Vec<MemoryFile>, String> {
    let files = memory_files_for_tool(&tool_id)
        .ok_or_else(|| format!("工具 {} 不支持记忆文件", tool_id))?;

    let mut result = Vec::new();
    for (name, path) in files {
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        let metadata = std::fs::metadata(&path).ok();
        let modified = metadata
            .and_then(|m| m.modified().ok())
            .map(|t| {
                let datetime: chrono::DateTime<chrono::Local> = t.into();
                datetime.format("%Y-%m-%d %H:%M").to_string()
            })
            .unwrap_or_else(|| "-".into());
        let size = content.len();
        result.push(MemoryFile {
            name,
            path,
            content,
            modified,
            size,
        });
    }
    Ok(result)
}

/// 读取本地文件并返回 base64 编码（用于 Tauri WebView 中 File API 受限时的替代方案）
#[tauri::command]
pub fn read_file_text(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("读取文本文件失败: {}", e))
}

#[tauri::command]
pub fn read_file_base64(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("读取文件失败: {}", e))?;
    Ok(base64_encode(&bytes))
}

/// 标准库手写 base64 编码（避免引入额外依赖）
pub fn base64_encode(input: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(CHARS[((n >> 18) & 63) as usize] as char);
        out.push(CHARS[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARS[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARS[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 截取主屏幕并返回 data URL（供前端插入到聊天输入预览区）
#[tauri::command]
pub fn capture_screen(app: tauri::AppHandle) -> Result<String, String> {
    use screenshots::Screen;

    // 1) 隐藏主窗口，避免截到自己（深色窗口缩略图）
    let main_window = app.get_webview_window("main");
    if let Some(ref w) = main_window {
        let _ = w.hide();
    }

    // RAII guard：函数任何路径 return 都会恢复窗口
    struct WindowGuard(Option<tauri::WebviewWindow>);
    impl Drop for WindowGuard {
        fn drop(&mut self) {
            if let Some(ref w) = self.0 {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    }
    let _guard = WindowGuard(main_window);

    // 2) 等屏幕重新绘制（OS 异步合成，最少 300ms）
    std::thread::sleep(std::time::Duration::from_millis(400));

    // 3) 截屏
    let screens = Screen::all().map_err(|e| format!("获取屏幕列表失败: {}", e))?;
    if screens.is_empty() {
        return Err("未检测到可用屏幕".to_string());
    }
    let img = screens[0]
        .capture()
        .map_err(|e| format!("截屏失败: {}", e))?;

    // 4) 编码 PNG → base64
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("codexhub_capture_{}.png", secs));
    image::DynamicImage::ImageRgba8(img)
        .save(&tmp)
        .map_err(|e| format!("保存截屏失败: {}", e))?;
    let bytes = std::fs::read(&tmp).map_err(|e| format!("读取截屏失败: {}", e))?;
    let _ = std::fs::remove_file(&tmp);
    Ok(format!("data:image/png;base64,{}", base64_encode(&bytes)))
}

//// 直接截图：不隐藏窗口，不等待，立刻截全屏并返回 base64
#[tauri::command]
pub fn capture_immediate() -> Result<String, String> {
    use screenshots::Screen;

    let screens = Screen::all().map_err(|e| format!("获取屏幕列表失败: {}", e))?;
    if screens.is_empty() {
        return Err("未检测到可用屏幕".to_string());
    }
    let img = screens[0]
        .capture()
        .map_err(|e| format!("截屏失败: {}", e))?;

    // 编码 PNG → base64
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("codexhub_capture_{}.png", secs));
    image::DynamicImage::ImageRgba8(img)
        .save(&tmp)
        .map_err(|e| format!("保存截屏失败: {}", e))?;
    let bytes = std::fs::read(&tmp).map_err(|e| format!("读取截屏失败: {}", e))?;
    let _ = std::fs::remove_file(&tmp);
    Ok(format!("data:image/png;base64,{}", base64_encode(&bytes)))
}

#[derive(serde::Serialize)]
pub struct WindowInfo {
    hwnd: String,
    title: String,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[tauri::command]
pub fn get_visible_windows() -> Result<Vec<WindowInfo>, String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowRect, IsWindowVisible,
        GetWindow, GW_OWNER,
    };
    use std::sync::Mutex;

    let windows: Mutex<Vec<WindowInfo>> = Mutex::new(Vec::new());

    use windows::Win32::Foundation::BOOL;
    unsafe extern "system" fn enum_proc(hwnd_raw: HWND, lparam: windows::Win32::Foundation::LPARAM) -> BOOL {
        let guard = &*(lparam.0 as *const Mutex<Vec<WindowInfo>>);
        if let Ok(mut w) = guard.lock() {
            if !IsWindowVisible(hwnd_raw).as_bool() { return BOOL(1); }
            let mut title_buf = [0u16; 512];
            let len = GetWindowTextW(hwnd_raw, &mut title_buf);
            if len == 0 { return BOOL(1); }
            let title = String::from_utf16_lossy(&title_buf[..len as usize]);
            if title.trim().is_empty() { return BOOL(1); }
            let _owner = GetWindow(hwnd_raw, GW_OWNER);
            if let Ok(owner) = &GetWindow(hwnd_raw, GW_OWNER) {
                if owner.0 != std::ptr::null_mut() { return BOOL(1); }
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd_raw, &mut rect).is_err() { return BOOL(1); }
            let w2 = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w2 < 50 || h < 30 { return BOOL(1); }
            w.push(WindowInfo {
                hwnd: format!("{:p}", hwnd_raw.0),
                title,
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            });
        }
        BOOL(1)
    }

    unsafe {
        let lparam = windows::Win32::Foundation::LPARAM(&windows as *const _ as isize);
        let _ = EnumWindows(Some(enum_proc), lparam);
    }

    let mut w = windows.into_inner().map_err(|e| format!("lock error: {}", e))?;
    w.sort_by(|a, b| {
        let area_a = ((a.right - a.left) * (a.bottom - a.top)) as i64;
        let area_b = ((b.right - b.left) * (b.bottom - b.top)) as i64;
        area_b.cmp(&area_a)
    });
    w.truncate(50);
    Ok(w)
}

#[tauri::command]
pub fn save_memory_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, &content)
        .map_err(|e| format!("保存失败: {}", e))
}

#[tauri::command]
pub fn delete_memory_file(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("文件不存在: {}", path));
    }
    // 二次保险：限制只能删除 .md / CLAUDE.md / MEMORY.md 等记忆文件
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if !name.ends_with(".md") {
        return Err(format!("仅允许删除 .md 记忆文件，拒绝删除: {}", name));
    }
    std::fs::remove_file(p)
        .map_err(|e| format!("删除失败: {}", e))
}

#[tauri::command]
pub async fn summarize_memory_file(file_content: String, tool_id: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    // 获取 API 配置
    let config = db.get_tool_api_config(&tool_id)?;
    let api_key = config["api_key"].as_str().ok_or("missing api_key")?.to_string();
    let base_url = config["base_url"].as_str().ok_or("missing base_url")?.to_string();
    let model = config["model"].as_str().ok_or("missing model")?.to_string();

    let prompt = format!("你是一个专业的记忆文件分析助手。请分析以下记忆文件的内容，提取关键信息并按结构化方式重写。\n\n要求：\n1. 提取所有事实性信息（用户身份、偏好、技术栈、项目背景等）\n2. 按类别整理（如：身份信息、技术偏好、项目信息、行为准则）\n3. 删除过期或重复内容\n4. 保持简洁、清晰\n5. 如果内容已有良好结构，只补充缺失的关键信息\n\n记忆文件内容：\n```\n{}\n```", file_content);

    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "user", "content": prompt}
        ],
        "stream": false
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {}", e))?;

    let resp = client.post(&url)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", api_key))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求 API 失败: {}", e))?;

    if !resp.status().is_success() {
        let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API 返回错误: {}", err_text));
    }

    let result: serde_json::Value = resp.json().await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    let content = result["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("API 返回格式异常")?
        .to_string();

    Ok(content)
}

#[tauri::command]
pub fn upload_skill_local(app: tauri::AppHandle, zip_path: String, slug: String) -> Result<String, String> {
    skills::upload_skill_local(app, zip_path, slug)
}

#[tauri::command]
pub fn get_skill_readme(app: tauri::AppHandle, slug: String) -> Result<String, String> {
    skills::get_skill_readme(app, slug)
}

#[tauri::command]
pub fn reinstall_skill_local(app: tauri::AppHandle, slug: String, zip_path: String) -> Result<String, String> {
    skills::reinstall_skill_local(app, slug, zip_path)
}

#[tauri::command]
pub fn export_skill_zip(app: tauri::AppHandle, slug: String, save_path: String) -> Result<String, String> {
    skills::export_skill_zip(app, slug, save_path)
}

#[tauri::command]
pub fn parse_binary_file(path: String) -> Result<String, String> {
    let ext = std::path::Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "pdf" => binary_parser::parse_pdf(&path),
        "docx" => binary_parser::parse_docx(&path),
        "pptx" | "pptm" => binary_parser::parse_pptx(&path),
        "xlsx" | "xlsm" => binary_parser::parse_xlsx(&path),
        _ => Err(format!(
            "不支持的文件格式: .{}\n目前支持: PDF (.pdf), Word (.docx), PPT (.pptx / .pptm), Excel (.xlsx / .xlsm)",
            ext
        )),
    }
}

