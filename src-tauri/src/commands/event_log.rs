//! Phase 1：事件溯源会话日志
//!
//! 把 Agent 每轮循环的关键步骤存为不可变 JSONL 事件，便于回放 / 审计 / 调试。
//! 设计来源：`docs/GENHUB_DSH_FUSION_DESIGN.md` 的 Phase 1。
//!
//! 存储路径：`~/.genhub/sessions/<session_id>.jsonl`（本地优先、隐私优先，不上云）。
//! 事件类型（kind）：SessionStart / UserMessage / AgentThought / ToolCall /
//! ToolResult / SubAgentSpawn / Retry / LoopDetected / TokenBudget / SessionEnd。
//!
//! 设计原则：纯追加写入，不改现有执行路径；写失败仅记日志，绝不影响对话。

use std::io::Write;
use std::path::PathBuf;

/// 返回会话日志目录 `~/.genhub/sessions`（自动创建）。
pub fn sessions_dir() -> PathBuf {
    let mut p = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push(".genhub");
    p.push("sessions");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// session_id 只允许字母数字与 `-_`，其余替换为 `_`，防止路径穿越。
fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn session_log_path(session_id: &str) -> PathBuf {
    let mut p = sessions_dir();
    p.push(format!("{}.jsonl", sanitize_id(session_id)));
    p
}

/// 追加一条事件（纯追加，不阻塞主流程）。
pub fn append_event(session_id: &str, kind: &str, data: serde_json::Value) {
    let entry = serde_json::json!({
        "ts": chrono::Utc::now().to_rfc3339(),
        "session_id": session_id,
        "kind": kind,
        "data": data,
    });
    let path = session_log_path(session_id);
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(mut f) => {
            let line = serde_json::to_string(&entry).unwrap_or_default();
            if writeln!(f, "{}", line).is_err() {
                log::warn!("[event_log] 写入事件失败: {}", path.display());
            }
        }
        Err(e) => log::warn!("[event_log] 无法打开会话日志 {}: {}", path.display(), e),
    }
}

/// 回放：读取某会话的全部事件（按写入顺序）。
/// Phase 1.5 前端时间线回看消费此 API。
#[tauri::command]
pub fn replay_session_events(session_id: String) -> Result<Vec<serde_json::Value>, String> {
    let path = session_log_path(&session_id);
    let mut out = Vec::new();
    match std::fs::read_to_string(&path) {
        Ok(content) => {
            for line in content.lines() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    out.push(v);
                }
            }
            Ok(out)
        }
        Err(e) => Err(format!("读取会话日志失败: {}", e)),
    }
}

/// 列出所有会话日志（按修改时间倒序），返回 (session_id, modified_secs)。
#[tauri::command]
pub fn list_sessions() -> Result<Vec<(String, i64)>, String> {
    let dir = sessions_dir();
    let mut res = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            if let Some(name) = e.file_name().to_str() {
                if name.ends_with(".jsonl") {
                    let id = name.trim_end_matches(".jsonl").to_string();
                    let mtime = e
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    res.push((id, mtime));
                }
            }
        }
    }
    res.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_log_append_and_replay() {
        let sid = format!("ut-{}", std::process::id());
        append_event(&sid, "SessionStart", serde_json::json!({"model": "test"}));
        append_event(&sid, "UserMessage", serde_json::json!({"content": "hi"}));
        let events = replay_session_events(sid.clone()).expect("回放失败");
        assert!(events.len() >= 2, "应至少回放 2 条事件");
        assert_eq!(events[0]["kind"], "SessionStart");
        assert_eq!(events[1]["kind"], "UserMessage");
        // 验证每行都是合法 JSON 且含必要字段
        for e in &events {
            assert!(e.get("ts").is_some());
            assert!(e.get("kind").is_some());
            assert!(e.get("data").is_some());
        }
        // 清理测试产物
        let _ = std::fs::remove_file(session_log_path(&sid));
    }
}
