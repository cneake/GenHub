// MCP Server Management commands
use crate::db::Database;
use crate::mcp::{self, McpServer, write_mcp_config_for_tool, read_mcp_config_for_tool};
use crate::process;
use serde_json;
use tauri::Manager;

// ===== MCP 缁狅紕鎮婇崨鎴掓姢 =====

#[tauri::command]
pub fn get_mcp_servers(db: tauri::State<'_, Database>) -> Result<Vec<McpServer>, String> {
    db.get_mcp_servers()
}

#[tauri::command]
pub fn get_mcp_server(id: String, db: tauri::State<'_, Database>) -> Result<Option<McpServer>, String> {
    db.get_mcp_server(&id)
}

#[tauri::command]
pub fn add_mcp_server(
    id: String,
    name: String,
    transport: String,
    command: Option<String>,
    args: Option<String>,
    url: Option<String>,
    env: Option<String>,
    headers: Option<String>,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.add_mcp_server(id, name, transport, command, args, url, env, headers)
}

#[tauri::command]
pub fn update_mcp_server(
    id: String,
    name: String,
    transport: String,
    command: Option<String>,
    args: Option<String>,
    url: Option<String>,
    env: Option<String>,
    headers: Option<String>,
    enabled: bool,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.update_mcp_server(&id, name, transport, command, args, url, env, headers, enabled)
}

#[tauri::command]
pub fn delete_mcp_server(id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_mcp_server(&id)
}

#[tauri::command]
pub fn get_mcp_server_tools(
    mcp_server_id: String,
    db: tauri::State<'_, Database>,
) -> Result<Vec<mcp::McpServerTool>, String> {
    db.get_mcp_server_tools(&mcp_server_id)
}

#[tauri::command]
pub fn get_tool_mcp_servers(
    tool_id: String,
    db: tauri::State<'_, Database>,
) -> Result<Vec<McpServer>, String> {
    db.get_tool_mcp_servers(&tool_id)
}

#[tauri::command]
pub fn toggle_mcp_server_tool(
    mcp_server_id: String,
    tool_id: String,
    enabled: bool,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.toggle_mcp_server_tool(&mcp_server_id, &tool_id, enabled)
}

/// 同步 MCP 配置到工具目录
#[tauri::command]
pub fn sync_mcp_config(
    tool_id: String,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    let servers = db.get_tool_mcp_servers(&tool_id)?;
    write_mcp_config_for_tool(&tool_id, &servers)
}

/// 获取 MCP 拓扑（Server → Tool 关联）
#[tauri::command]
pub fn get_mcp_topology(db: tauri::State<'_, Database>) -> Result<serde_json::Value, String> {
    db.get_mcp_topology()
}

/// WordPress page HTML parsing and version detection
#[tauri::command]
pub fn read_mcp_config(tool_id: String) -> Result<serde_json::Value, String> {
    read_mcp_config_for_tool(&tool_id)
}

/// 一键启动所有 MCP 服务器(真正启动进程)
#[tauri::command]
pub async fn start_all_mcp(db: tauri::State<'_, Database>) -> Result<String, String> {
    use process::{start_all_enabled, stop_all_running};

    // 先清理旧的运行记录
    let existing = db.get_mcp_servers().unwrap_or_default();
    if existing.iter().any(|s| s.running || s.pid.is_some()) {
        let _ = stop_all_running(existing).await;
    }

    // npx 可用性检测（直接 node 跑 npx-cli.js，绕过 npx.cmd 的 cmd 8.0 解析 bug）
    use process::find_npx_cli_js;
    if let Err(e) = find_npx_cli_js() {
        return Err(format!("❌ npx 不可用 ({})", e));
    }

    let servers = db.get_mcp_servers().unwrap_or_default();
    let (success, failed) = start_all_enabled(servers.clone()).await;

    // 更新数据库中的 PID
    for s in &servers {
        if s.enabled {
            if let Some(pid) = process::MCP_PIDS.get(&s.id) {
                db.set_mcp_process(&s.id, *pid as i64, true).ok();
            }
        }
    }

    if success.is_empty() && failed.is_empty() {
        return Ok("📭 暂无启用的 MCP 服务器".to_string());
    }
    let mut msg = vec![];
    if !success.is_empty() { msg.push(format!("✅ 启动: {}", success.join(", "))); }
    if !failed.is_empty() { msg.push(format!("❌ 失败: {}", failed.join(", "))); }
    Ok(msg.join("\n"))
}

/// 启动单个 MCP 服务器
#[tauri::command]
pub async fn start_mcp_server(id: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    use process::start_mcp_process;

    let servers = db.get_mcp_servers().unwrap_or_default();
    let server = servers.iter().find(|s| s.id == id)
        .ok_or_else(|| format!("MCP 服务器 {} 不存在", id))?;

    if server.transport != "stdio" {
        return Err("仅支持 stdio 类型的 MCP 服务器".to_string());
    }

    let command = server.command.as_ref().ok_or("缺少命令")?;
    let args_str = &server.args;
    let args: Vec<String> = match args_str {
        Some(s) if !s.is_empty() => {
            serde_json::from_str::<Vec<String>>(s).unwrap_or_default()
        }
        _ => vec![],
    };

    let pid = start_mcp_process(&server.id, command, &args).await
        .map_err(|e| format!("启动失败: {}", e))?;

    db.set_mcp_process(&server.id, pid as i64, true).ok();

    Ok(format!("✅ {} 已启动 (PID {})", server.name, pid))
}

/// 停止单个 MCP 服务器
#[tauri::command]
pub async fn stop_mcp_server(id: String, db: tauri::State<'_, Database>) -> Result<String, String> {
    use process::{kill_pid, MCP_PIDS};

    // 1. 先查 in-memory MCP_PIDS；查不到再回退到 DB（处理 app 重启 / npx wrapper 退出等场景）
    let pid: u32 = match MCP_PIDS.get(&id).map(|p| *p) {
        Some(p) => p,
        None => match db.get_mcp_server(&id) {
            Ok(Some(s)) if s.running => match s.pid {
                Some(p) => p,
                None => return Err("进程未运行或 PID 未记录".to_string()),
            },
            _ => return Err("进程未运行或 PID 未记录".to_string()),
        },
    };

    // 2. taskkill 失败（npx wrapper 已退出 / 进程本来就不在了）也视为成功，清理状态
    let killed = kill_pid(pid).await;
    MCP_PIDS.remove(&id);
    db.set_mcp_process(&id, 0, false).ok();

    if killed {
        Ok(format!("✅ 已停止 (PID {})", pid))
    } else {
        Ok(format!("✅ 已停止 (PID {} 已退出)", pid))
    }
}

/// 一键停止所有 MCP 服务器(真正杀掉进程)
#[tauri::command]
pub async fn stop_all_mcp(db: tauri::State<'_, Database>) -> Result<String, String> {
    use process::stop_all_running;

    let servers = db.get_mcp_servers().unwrap_or_default();
    let stopped = stop_all_running(servers).await;

    // 清除所有 PID 记录。
    // ⚠️ 历史 bug：这里原本是 `db.set_all_mcp_enabled(false)`，会把用户配置的「启用」开关
    //    全部关掉——点一次「全部停止」后，「全部启动」就永远无事可做（返回"暂无启用"）。
    //    「停止」= 停进程，不应改动「是否启用」这个用户配置项。注释与代码不符即源于此。
    let all_servers = db.get_mcp_servers().unwrap_or_default();
    for s in all_servers {
        db.clear_mcp_process(&s.id).ok();
    }

    if stopped.is_empty() {
        return Ok("📭 没有正在运行的 MCP 服务器".to_string());
    }
    Ok(format!("⏹ 已停止: {}", stopped.join(", ")))
}

/// 把运行时注册表已发现的 MCP 工具按 server 分组（裸工具名），供面板展示。
/// 抽成独立函数便于单测（不依赖 Window）：注册表在会话启动（chat.rs）与 refresh_mcp_tools 时被填充。
/// 注意：直接读内存注册表，不落 mcp_server_tools 表——该表 tool_id 有 FK→cli_tools，
/// 而 MCP 动态工具名（mcp__<id>__<tool>）并非 cli_tools，落库会触发外键冲突。
pub(crate) async fn group_discovered_tools(
    reg: &crate::mcp_client::McpRegistry,
) -> serde_json::Value {
    use std::collections::HashMap;
    let defs = reg.cached_tool_defs().await;

    // 按 server 分组裸工具名（去掉 mcp__<server>__ 前缀）
    let mut by_server: HashMap<String, Vec<String>> = HashMap::new();
    for d in &defs {
        let name = d
            .get("function")
            .and_then(|f| f.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or_default();
        if let Some(rest) = name.strip_prefix("mcp__") {
            let parts: Vec<&str> = rest.split("__").collect();
            if parts.len() >= 2 {
                let sid = parts[0].to_string();
                let tool = parts[1..].join("__");
                by_server.entry(sid).or_default().push(tool);
            }
        }
    }

    let servers: serde_json::Value = by_server
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::json!(v)))
        .collect();
    serde_json::json!({ "servers": servers, "total": defs.len() })
}

/// 刷新 MCP 工具发现：连接所有启用的 server，拉取工具清单，写入运行时注册表
/// （与 Agent 会话同一实例，工具立即可用）。面板通过 get_discovered_mcp_tools 读取。
#[tauri::command]
pub async fn refresh_mcp_tools(
    window: tauri::Window,
    db: tauri::State<'_, Database>,
) -> Result<serde_json::Value, String> {
    let reg = window.app_handle().state::<crate::mcp_client::McpRegistry>();
    // 并发刷新 + 单 server 超时（已在 mcp_client.rs 实现）；整体再加 60s 兜底
    let _ = tokio::time::timeout(std::time::Duration::from_secs(60), reg.refresh(db.inner())).await;
    Ok(group_discovered_tools(&reg).await)
}

/// 读取已发现的 MCP 工具（按 server 分组），供管理面板实时展示 Agent 可用工具。
#[tauri::command]
pub async fn get_discovered_mcp_tools(
    window: tauri::Window,
) -> Result<serde_json::Value, String> {
    let reg = window.app_handle().state::<crate::mcp_client::McpRegistry>();
    Ok(group_discovered_tools(&reg).await)
}

