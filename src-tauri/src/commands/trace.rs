// 任务链可视化（Phase A）：trace 节点结构 + 前端事件发射
// 主 Agent 在 N 轮工具循环中 emit `trace_node`；前端 TaskChain 组件接收并绘制执行图。
// 子 Agent（Phase C）会把 is_sidechain=true 的分支节点挂到父节点下，复用同一套事件。

use serde::Serialize;
use tauri::Emitter;

/// 任务链中的一个节点：一轮用户消息 / 一轮 assistant 思考 / 一次工具调用 / 一个子 Agent 分支
#[derive(Serialize, Clone)]
pub struct TraceNode {
    /// 稳定唯一 id（主 Agent 工具调用 = tool_call_id；用户 = usr-<session>；轮次 = rnd-<session>-<round>）
    pub id: String,
    /// 父节点 id；根节点为 None
    pub parent_id: Option<String>,
    pub session_id: String,
    /// "user" | "assistant" | "tool" | "subagent"
    pub role: String,
    /// 工具名 / 子 Agent 名（user/assistant 可空）
    pub name: Option<String>,
    /// 工具入参（完整）；用户消息时为 prompt
    pub input: Option<String>,
    /// 工具结果（完整，前端折叠显示）；失败/拒绝时即错误文本
    pub output: Option<String>,
    pub duration_ms: Option<u64>,
    /// true = 子 Agent 分支（Phase C）
    pub is_sidechain: bool,
    pub round: u32,
    /// "running" | "ok" | "denied" | "error"
    pub status: String,
}

/// 新增一个 trace 节点（若前端已挂载 TaskChain 视图则实时追加到执行图）
pub fn emit_trace_node(window: &tauri::Window, node: &TraceNode) {
    let _ = window.emit(
        "trace_node",
        serde_json::to_value(node).unwrap_or(serde_json::Value::Null),
    );
}

/// 一次新会话开始：通知前端清空上一会话的任务链图
pub fn emit_trace_session_start(window: &tauri::Window, session_id: &str) {
    let _ = window.emit(
        "trace_session_start",
        serde_json::json!({ "session_id": session_id }),
    );
}
