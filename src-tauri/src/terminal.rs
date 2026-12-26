// 内嵌终端 PTY 管理
// Windows 下通过 ConPTY（伪终端）启动子进程，子进程拥有真实 TTY，
// 使 Claude Code / Codex / Hermes Agent 等交互式 TUI 工具正常运行。
// 前端 xterm.js 通过 Tauri event 交互。

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::LazyLock;
use dashmap::DashMap;
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use tokio::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// 终端会话状态
pub struct TerminalSession {
    /// PTY master 句柄（用于 resize / 关闭）
    pub master: Mutex<Option<Box<dyn portable_pty::MasterPty + Send>>>,
    /// PTY 输入 writer
    pub writer: Mutex<Option<Box<dyn Write + Send>>>,
    /// PTY 子进程
    pub child: Mutex<Option<Box<dyn portable_pty::Child + Send + Sync>>>,
    pub tool_id: String,
    pub tool_name: String,
}

/// 全局终端会话表：session_id -> TerminalSession
pub static TERMINALS: LazyLock<DashMap<String, TerminalSession>, fn() -> DashMap<String, TerminalSession>> =
    LazyLock::new(DashMap::new);

/// 工具命令映射
fn get_tool_command(tool_id: &str) -> Option<(String, String)> {
    match tool_id {
        "claude-code" => Some(("claude".to_string(), "Claude Code".to_string())),
        "codex" => Some(("codex".to_string(), "Codex CLI".to_string())),
        "gemini-cli" => Some(("gemini".to_string(), "Gemini CLI".to_string())),
        "opencode" => Some(("opencode".to_string(), "OpenCode".to_string())),
        "openclaw" => Some(("openclaw".to_string(), "OpenClaw".to_string())),
        "hermes-agent" => Some(("hermes".to_string(), "Hermes Agent".to_string())),
        _ => None,
    }
}

/// 创建终端会话，返回 session_id
/// cwd: 可选的工作目录，默认用户主目录
#[tauri::command]
pub async fn create_terminal_session(
    app: AppHandle,
    tool_id: String,
    cwd: Option<String>,
) -> Result<String, String> {
    let (cmd, name) = get_tool_command(&tool_id).ok_or("未知工具")?;

    // 检查命令是否存在
    let mut check = tokio::process::Command::new("where");
    check.arg(&cmd);
    #[cfg(target_os = "windows")]
    check.creation_flags(0x08000000);
    let check = check
        .output()
        .await
        .map_err(|e| format!("检查命令失败: {}", e))?;

    if !check.status.success() {
        return Err(format!("{} 未安装或不在 PATH 中", cmd));
    }

    // 确定工作目录：用户指定 > 用户主目录
    let work_dir = match cwd {
        Some(ref p) if !p.is_empty() => p.clone(),
        _ => dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "/".to_string()),
    };

    let session_id = format!("term_{}_{}", tool_id, chrono_timestamp());

    // ConPTY：子进程获得真实 TTY，TUI 应用（prompt_toolkit / Ink / ratatui）才能保持交互
    // 旧实现用 Stdio::piped() 模拟，所有 TUI 工具都会因 isatty()=false 立即退出
    let pty_system = NativePtySystem::default();
    let pair = pty_system
        .openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("创建伪终端失败: {}", e))?;

    let shell = if cfg!(target_os = "windows") { "cmd" } else { "sh" };
    let mut command = CommandBuilder::new(shell);
    command.cwd(&work_dir);

    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| format!("启动失败: {}", e))?;
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("获取终端输出失败: {}", e))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("获取终端输入失败: {}", e))?;
    // slave 已不需要，随 pair.slave drop；master 移入会话保存

    let session = TerminalSession {
        master: Mutex::new(Some(pair.master)),
        writer: Mutex::new(Some(writer)),
        child: Mutex::new(Some(child)),
        tool_id: tool_id.clone(),
        tool_name: name,
    };

    TERMINALS.insert(session_id.clone(), session);

    // 输出转发线程：阻塞读 PTY → Tauri event → 前端 xterm.js
    let sid = session_id.clone();
    let app_clone = app.clone();
    std::thread::spawn(move || {
        let mut reader = reader;
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let output = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = app_clone.emit(
                        "terminal_output",
                        serde_json::json!({
                            "session_id": sid,
                            "data": output,
                        }),
                    );
                }
            }
        }
        // PTY 关闭（进程退出或会话被杀）→ 通知前端
        let _ = app_clone.emit("terminal_exit", serde_json::json!({ "session_id": sid }));
        TERMINALS.remove(&sid);
    });

    Ok(session_id)
}

/// 向终端写入输入
#[tauri::command]
pub async fn write_terminal(session_id: String, data: String) -> Result<(), String> {
    let term_ref = TERMINALS.get(&session_id).ok_or("终端不存在")?;
    let mut writer_guard = term_ref.writer.lock().await;
    let writer = writer_guard.take().ok_or("stdin 已关闭")?;
    // PTY 写入是阻塞 IO，放到阻塞线程池，避免卡住异步运行时
    let (writer, result) = tokio::task::spawn_blocking(move || {
        let mut writer = writer;
        let result = writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush());
        (writer, result)
    })
    .await
    .map_err(|e| format!("写入任务失败: {}", e))?;
    *writer_guard = Some(writer);
    result.map_err(|e| format!("写入失败: {}", e))
}

/// 调整终端大小（ConPTY resize）
#[tauri::command]
pub async fn resize_terminal(session_id: String, cols: u16, rows: u16) -> Result<(), String> {
    let term_ref = TERMINALS.get(&session_id).ok_or("终端不存在")?;
    let mut master_guard = term_ref.master.lock().await;
    if let Some(master) = master_guard.as_mut() {
        master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("调整终端大小失败: {}", e))?;
    }
    Ok(())
}

/// 关闭终端会话
#[tauri::command]
pub async fn close_terminal(session_id: String) -> Result<(), String> {
    if let Some((_, term)) = TERMINALS.remove(&session_id) {
        // 先杀子进程（阻塞 IO 放线程池）
        {
            let mut child_guard = term.child.lock().await;
            if let Some(mut child) = child_guard.take() {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = child.kill();
                    let _ = child.wait();
                })
                .await;
            }
        }
        // drop master 关闭 ConPTY，输出读取线程随之收到 EOF
        {
            let mut master_guard = term.master.lock().await;
            master_guard.take();
        }
    }
    Ok(())
}

/// 列出活跃的终端会话
#[tauri::command]
pub async fn list_terminals() -> Vec<HashMap<String, String>> {
    TERMINALS
        .iter()
        .map(|entry| {
            let mut map = HashMap::new();
            map.insert("session_id".to_string(), entry.key().clone());
            map.insert("tool_id".to_string(), entry.value().tool_id.clone());
            map.insert("tool_name".to_string(), entry.value().tool_name.clone());
            map
        })
        .collect()
}

fn chrono_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_string())
}
