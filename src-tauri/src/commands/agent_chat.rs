// 真实 Agent 对话 — PTY 持久会话
// 直接启动 Agent CLI，通过 stdin/stdout 管道双向通信
// 与 terminal.rs 不同：不包装 cmd.exe，使用空闲超时检测消息边界

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;
use dashmap::DashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::process::Stdio;
use tokio::process::{Child, Command, ChildStdin, ChildStdout};
use tokio::sync::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// 空闲超时：Agent 停止输出这么长时间后，认为一轮响应结束
const IDLE_TIMEOUT_MS: u64 = 3000;

/// 流式输出缓冲区每次读取大小
const READ_BUF_SIZE: usize = 4096;

/// Agent 会话状态
pub struct AgentChatSession {
    pub child: Mutex<Option<Child>>,
    pub stdin: Mutex<Option<ChildStdin>>,
    pub stdout: Mutex<Option<ChildStdout>>,
    pub tool_id: String,
    pub tool_name: String,
    pub cwd: String,
    pub alive: Mutex<bool>,
}

/// 全局 Agent 对话会话表：session_id -> AgentChatSession
pub static AGENT_CHATS: LazyLock<DashMap<String, AgentChatSession>, fn() -> DashMap<String, AgentChatSession>> =
    LazyLock::new(DashMap::new);

/// Agent CLI 命令映射
pub fn get_agent_command(tool_id: &str) -> Option<(&'static str, &'static str)> {
    match tool_id {
        "claude-code" => Some(("claude", "Claude Code")),
        "codex" => Some(("codex", "Codex CLI")),
        "gemini-cli" => Some(("gemini", "Gemini CLI")),
        "opencode" => Some(("opencode", "OpenCode")),
        "openclaw" => Some(("openclaw", "OpenClaw")),
        "hermes-agent" => Some(("hermes", "Hermes Agent")),
        _ => None,
    }
}

/// 发送给前端的 token 事件负载
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct AgentTokenPayload {
    pub session_id: String,
    pub token: String,
    pub tool_id: String,
}

/// 响应完成事件负载
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct AgentDonePayload {
    pub session_id: String,
    pub full_text: String,
    pub tool_id: String,
}

/// 会话状态变化
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct AgentStatusPayload {
    pub session_id: String,
    pub tool_id: String,
    pub status: String,
    pub message: String,
}

// ── 辅助函数 ──

fn chrono_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

/// stdout 读取循环：流式发送 token，空闲超时判定响应完成
fn spawn_stdout_reader(app: AppHandle, session_id: String, tool_id: String) {
    tauri::async_runtime::spawn(async move {
        let mut buf = vec![0u8; READ_BUF_SIZE];
        let mut accumulated = String::new();

        loop {
            // 读取 stdout，带空闲超时
            let read_result = {
                let entry = match AGENT_CHATS.get(&session_id) {
                    Some(e) => e,
                    None => break,
                };
                let mut out_guard = entry.stdout.lock().await;
                match out_guard.as_mut() {
                    None => break,
                    Some(reader) => {
                        tokio::time::timeout(
                            Duration::from_millis(IDLE_TIMEOUT_MS),
                            reader.read(&mut buf),
                        )
                        .await
                    }
                }
            };

            match read_result {
                // 超时：当前这一轮响应结束
                Err(_elapsed) => {
                    if !accumulated.is_empty() {
                        let full = std::mem::take(&mut accumulated);
                        let _ = app.emit("agent_chat_done", AgentDonePayload {
                            session_id: session_id.clone(),
                            full_text: full,
                            tool_id: tool_id.clone(),
                        });
                    }
                    // 继续等待下一轮用户输入
                    continue;
                }
                // EOF 或读取错误
                Ok(Ok(0)) | Ok(Err(_)) => {
                    if !accumulated.is_empty() {
                        let full = std::mem::take(&mut accumulated);
                        let _ = app.emit("agent_chat_done", AgentDonePayload {
                            session_id: session_id.clone(),
                            full_text: full,
                            tool_id: tool_id.clone(),
                        });
                    }
                    let _ = app.emit("agent_chat_status", AgentStatusPayload {
                        session_id: session_id.clone(),
                        tool_id: tool_id.clone(),
                        status: "stopped".into(),
                        message: "Agent 进程已退出".into(),
                    });
                    if let Some(entry) = AGENT_CHATS.get(&session_id) {
                        let mut alive = entry.alive.lock().await;
                        *alive = false;
                    }
                    AGENT_CHATS.remove(&session_id);
                    break;
                }
                // 有数据
                Ok(Ok(n)) => {
                    let text = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = app.emit("agent_chat_token", AgentTokenPayload {
                        session_id: session_id.clone(),
                        token: text.clone(),
                        tool_id: tool_id.clone(),
                    });
                    accumulated.push_str(&text);
                    // 继续循环读取更多
                }
            }
        }
        log::info!("[agent_chat] stdout reader exited for session {}", session_id);
    });
}

// ── Tauri Commands ──

/// 启动 Agent 对话会话，返回 session_id
#[tauri::command]
pub async fn agent_chat_start(
    app: AppHandle,
    tool_id: String,
    cwd: Option<String>,
) -> Result<String, String> {
    let (cmd, name) = get_agent_command(&tool_id)
        .ok_or_else(|| format!("不支持的 Agent: {}", tool_id))?;

    // 检查命令是否存在
    let check = Command::new("where")
        .arg(cmd)
        .creation_flags(0x08000000)
        .output()
        .await
        .map_err(|e| format!("检查命令失败: {}", e))?;

    if !check.status.success() {
        return Err(format!("{} 未安装或不在 PATH 中", cmd));
    }

    // 确定工作目录
    let work_dir = match cwd {
        Some(ref p) if !p.is_empty() => p.clone(),
        _ => dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string()),
    };

    let session_id = format!("agent_{}_{}", tool_id, chrono_timestamp());

    // 直接启动 Agent CLI（不同于 terminal 包装 cmd.exe）
    let mut child = Command::new(cmd)
        .current_dir(&work_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| format!("启动 Agent 失败: {}", e))?;

    let stdin = child.stdin.take().ok_or("无法获取 stdin")?;
    let stdout = child.stdout.take().ok_or("无法获取 stdout")?;

    let session = AgentChatSession {
        child: Mutex::new(Some(child)),
        stdin: Mutex::new(Some(stdin)),
        stdout: Mutex::new(Some(stdout)),
        tool_id: tool_id.clone(),
        tool_name: name.to_string(),
        cwd: work_dir.clone(),
        alive: Mutex::new(true),
    };

    AGENT_CHATS.insert(session_id.clone(), session);

    // 启动 stderr 读取（避免管道堵塞）
    let sid = session_id.clone();
    let tid = tool_id.clone();
    tauri::async_runtime::spawn(async move {
        // stderr 从 child 获取
        if let Some(entry) = AGENT_CHATS.get(&sid) {
            let mut child_guard = entry.child.lock().await;
            if let Some(ref mut child) = *child_guard {
                if let Some(mut stderr) = child.stderr.take() {
                    drop(child_guard);
                    let mut buf = [0u8; READ_BUF_SIZE];
                    loop {
                        match stderr.read(&mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                let text = String::from_utf8_lossy(&buf[..n]);
                                log::debug!("[agent_chat:{}] stderr: {}", tid, text.trim());
                            }
                        }
                    }
                }
            }
        }
    });

    // 启动 stdout 读取任务
    spawn_stdout_reader(app.clone(), session_id.clone(), tool_id.clone());

    // 等待 Agent 初始化
    tokio::time::sleep(Duration::from_millis(800)).await;

    let _ = app.emit("agent_chat_status", AgentStatusPayload {
        session_id: session_id.clone(),
        tool_id: tool_id.clone(),
        status: "running".into(),
        message: format!("{} 已启动 (工作目录: {})", name, work_dir),
    });

    log::info!("[agent_chat] started session {} for {} in {}", session_id, tool_id, work_dir);

    Ok(session_id)
}

/// 发送消息到 Agent（stdin + Enter）
#[tauri::command]
pub async fn agent_chat_send(
    session_id: String,
    message: String,
) -> Result<(), String> {
    let entry = AGENT_CHATS.get(&session_id).ok_or("Agent 会话不存在或已关闭")?;

    {
        let alive = entry.alive.lock().await;
        if !*alive {
            return Err("Agent 进程已退出".to_string());
        }
    }

    let mut stdin_guard = entry.stdin.lock().await;
    match stdin_guard.as_mut() {
        Some(writer) => {
            let input = format!("{}\n", message);
            writer
                .write_all(input.as_bytes())
                .await
                .map_err(|e| format!("写入 stdin 失败: {}", e))?;
            writer.flush().await.map_err(|e| format!("flush 失败: {}", e))?;
            log::info!(
                "[agent_chat:{}] sent: {}",
                entry.tool_id,
                if message.len() > 100 { &message[..100] } else { &message }
            );
            Ok(())
        }
        None => {
            let mut alive = entry.alive.lock().await;
            *alive = false;
            Err("Agent 进程输入管道已关闭".to_string())
        }
    }
}

/// 停止 Agent 对话会话
#[tauri::command]
pub async fn agent_chat_stop(app: AppHandle, session_id: String) -> Result<(), String> {
    if let Some((_, entry)) = AGENT_CHATS.remove(&session_id) {
        let mut alive = entry.alive.lock().await;
        *alive = false;
        let mut child_guard = entry.child.lock().await;
        if let Some(mut child) = child_guard.take() {
            child.kill().await.ok();
            child.wait().await.ok();
        }
        let _ = app.emit("agent_chat_status", AgentStatusPayload {
            session_id: session_id.clone(),
            tool_id: entry.tool_id.clone(),
            status: "stopped".into(),
            message: "已手动停止".into(),
        });
        log::info!("[agent_chat] stopped session {}", session_id);
    }
    Ok(())
}

/// 列出活跃的 Agent 对话会话
#[tauri::command]
pub async fn agent_chat_list() -> Vec<HashMap<String, String>> {
    AGENT_CHATS
        .iter()
        .map(|entry| {
            let mut map = HashMap::new();
            map.insert("session_id".to_string(), entry.key().clone());
            map.insert("tool_id".to_string(), entry.value().tool_id.clone());
            map.insert("tool_name".to_string(), entry.value().tool_name.clone());
            map.insert("cwd".to_string(), entry.value().cwd.clone());
            map
        })
        .collect()
}

/// 检查 Agent 命令是否可用
#[tauri::command]
pub async fn agent_chat_check(tool_id: String) -> Result<bool, String> {
    let (cmd, _) = get_agent_command(&tool_id)
        .ok_or_else(|| format!("不支持的 Agent: {}", tool_id))?;
    let check = Command::new("where")
        .arg(cmd)
        .creation_flags(0x08000000)
        .output()
        .await
        .map_err(|e| format!("检查失败: {}", e))?;
    Ok(check.status.success())
}
