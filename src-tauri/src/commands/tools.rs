// Tool Management, Version & Upgrade, Detection Cache, Config Template, Provider Activation
use crate::db::{self, Database};
use crate::config_writer;
use std::os::windows::process::CommandExt;

// ===== Provider Activation =====
#[tauri::command]
pub fn get_cli_tools(db: tauri::State<'_, Database>) -> Result<Vec<db::CliTool>, String> {
    db.get_cli_tools()
}
#[tauri::command]
pub fn get_cli_tools_with_installed(db: tauri::State<'_, Database>) -> Result<Vec<(db::CliTool, bool)>, String> {
    db.get_cli_tools_with_installed()
}
#[tauri::command]
pub fn get_active_provider_for_tool(tool_id: String, db: tauri::State<'_, Database>) -> Result<Option<String>, String> {
    db.get_active_provider_for_tool(&tool_id)
}
#[tauri::command]
pub fn activate_provider_for_tool(tool_id: String, provider_id: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    db.activate_provider_for_tool(&tool_id, &provider_id)
}

// ===== Config Template =====
#[tauri::command]
pub fn save_config_template(name: String, description: String, tool_provider_map: std::collections::HashMap<String, String>, db: tauri::State<'_, Database>) -> Result<db::ConfigTemplate, String> {
    db.save_config_template(&name, &description, &tool_provider_map)
}
#[tauri::command]
pub fn update_config_template(id: String, name: String, description: String, tool_provider_map: std::collections::HashMap<String, String>, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.update_config_template(&id, &name, &description, &tool_provider_map)
}
#[tauri::command]
pub fn delete_config_template(id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_config_template(&id)
}
#[tauri::command]
pub fn apply_config_template(id: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    let templates = db.get_config_templates()?;
    let t = templates.into_iter().find(|t| t.id == id).ok_or("template not found")?;
    let mut applied = 0u32;
    for (tool_id, provider_id) in &t.tool_provider_map {
        if db.activate_provider_for_tool(tool_id, provider_id).is_ok() {
            applied += 1;
        }
    }
    Ok(format!("已应用 {} 个工具配置", applied))
}

// ===== Detection Cache =====
#[tauri::command]
pub fn save_detection_cache(results: Vec<(String, bool)>, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.save_detection_cache(&results)
}
#[tauri::command]
pub fn load_detection_cache(db: tauri::State<'_, Database>) -> Result<Vec<(String, bool)>, String> {
    db.load_detection_cache()
}

// ===== Tool Management =====
#[tauri::command]
pub fn has_detected_before(db: tauri::State<'_, Database>) -> Result<bool, String> {
    Ok(db.has_detected_before())
}

#[tauri::command]
pub fn clear_detection_cache(db: tauri::State<'_, Database>) -> Result<(), String> {
    db.clear_detection_cache()
}

#[tauri::command]
pub fn install_npm_package(pkg: String) -> Result<String, String> {
    use std::process::Command;
    let output = Command::new("cmd")
        .args(["/c", &format!("npm install -g {}", pkg)])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("执行失败: {}", e))?;
    if output.status.success() {
        Ok(format!("{} 安装成功", pkg))
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        Err(format!("安装失败: {}", err))
    }
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    opener::open(&url).map_err(|e| e.to_string())
}

/// 让 Agent 在应用内打开「预览」标签（iframe 浏览器），而非系统浏览器。
/// 前端监听 `open-preview-tab` 事件并打开 PreviewTab。可选传入 url。
#[tauri::command]
pub fn open_preview_tab(app: tauri::AppHandle, url: Option<String>) -> Result<(), String> {
    use tauri::Emitter;
    let _ = app.emit("open-preview-tab", url);
    Ok(())
}

#[tauri::command]
pub fn launch_tool(tool_id: String) -> Result<(), String> {
    config_writer::launch_tool(tool_id)
}
#[tauri::command]
pub fn detect_installed_tools_cmd() -> Vec<String> {
    config_writer::detect_installed_tools()
}
#[tauri::command]
pub fn detect_tools_detail() -> Vec<config_writer::ToolDetectResult> {
    config_writer::detect_tools_detail()
}

// ===== Version & Upgrade =====
#[tauri::command]
pub fn get_tool_local_version(tool_id: String) -> Result<String, String> {
    config_writer::get_local_version(&tool_id)
}
#[tauri::command]
pub async fn get_tool_npm_version(tool_id: String) -> Result<String, String> {
    config_writer::get_npm_latest_version(&tool_id).await
}
#[tauri::command]
pub fn upgrade_npm_tool(tool_id: String) -> Result<String, String> {
    config_writer::upgrade_tool(&tool_id)
}

/// 带进度的升级
#[tauri::command]
pub async fn upgrade_npm_tool_with_progress(
    window: tauri::Window,
    tool_id: String,
) -> Result<String, String> {
    config_writer::upgrade_tool_with_progress(&tool_id, Some(&window)).await
}

#[tauri::command]
pub fn install_npm_tool(tool_id: String, npm_package: String) -> Result<String, String> {
    config_writer::install_tool(&tool_id, &npm_package)
}

/// 带进度的安装（会发出 tool_install_progress 事件）
#[tauri::command]
pub async fn install_npm_tool_with_progress(
    window: tauri::Window,
    tool_id: String,
    npm_package: String,
) -> Result<String, String> {
    config_writer::install_tool_with_progress(&tool_id, &npm_package, Some(&window)).await
}

/// 取消当前正在进行的工具安装/升级
#[tauri::command]
pub fn cancel_tool_install() -> Result<(), String> {
    crate::tool_downloader::request_cancel();
    Ok(())
}

/// 通过 PowerShell 静默安装 download 类型工具（如 Grok Build）
#[tauri::command]
pub async fn install_download_tool(
    window: tauri::Window,
    tool_id: String,
    install_url: String,
) -> Result<String, String> {
    config_writer::install_download_tool(&tool_id, &install_url, Some(&window))
}

#[tauri::command]
pub async fn open_install_page(url: String) -> Result<String, String> {
    use std::process::Stdio;
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(&["/c", "start", "", &url])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(format!("已打开: {}", url)),
        Ok(out) => Err(format!("打开失败: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => Err(format!("打开失败: {}", e)),
    }
}
#[tauri::command]
pub fn uninstall_npm_tool(tool_id: String) -> Result<String, String> {
    config_writer::uninstall_tool(&tool_id)
}
#[tauri::command]
pub fn diagnose_tool_conflicts(tool_id: String) -> Result<config_writer::DiagnoseResult, String> {
    config_writer::diagnose_tool_conflicts(&tool_id)
}
#[tauri::command]
pub async fn check_tool_upgrade(tool_id: String) -> Result<(String, String, bool), String> {
    config_writer::check_tool_upgrade(&tool_id).await
}

#[tauri::command]
pub fn get_all_tool_configs() -> Vec<config_writer::ToolConfigEntry> {
    config_writer::get_all_tool_configs()
}
#[tauri::command]
pub fn get_current_tool_config(tool_id: String) -> Option<config_writer::CurrentToolConfig> {
    config_writer::get_current_config(&tool_id)
}

