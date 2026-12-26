// Phase C: 子 Agent 委派（借鉴 DeepSeek Harness 的 Agent Preset 思路：
// 不同 mode = 不同「系统提示词 + 工具集 + 运行规则」的预设组合）
//
// 主 Agent 通过 delegate_agent 工具把独立子任务委派给子 Agent；
// 子 Agent 在自己的小循环里跑工具（非流式请求，不占用主对话流），
// trace 节点以 is_sidechain=true 挂到 delegate_agent 工具节点下，
// 复用 TaskChain 前端绘制；高危工具照走 harness 权限审批弹窗。
//
// 递归深度限制：子 Agent 的工具表里【没有】delegate_agent，天然只有一层。

use crate::db::Database;
use super::harness_tools;
use super::trace::{TraceNode, emit_trace_node};
use tauri::Emitter;
use tauri::Manager;

/// 子 Agent 最多跑几轮工具调用（主 Agent 是 15 轮，子任务应更聚焦）
const SUB_MAX_ROUNDS: usize = 8;
/// 子 Agent 独立 token 预算（主 Agent 200K，子 Agent 任务更小）
const SUB_MAX_TOKENS: i64 = 60_000;

/// 每种 mode 允许的内置工具集（preset 的「工具集」部分）
/// - general：调研只读
/// - plan：   规划只读（同样的工具，提示词要求输出计划）
/// - build：  执行档全量（写文件/执行命令受权限弹窗审批）
fn allowed_tools(mode: &str) -> Vec<&'static str> {
    match mode {
        "plan" => vec![
            "read_file", "list_dir", "grep_files", "find_files",
            "web_search", "web_fetch", "memory_search",
        ],
        "build" => vec![
            "read_file", "write_file", "edit_file", "list_dir",
            "grep_files", "run_command", "find_files",
            "web_search", "web_fetch", "memory_search", "memory_write",
        ],
        _ => vec![
            "read_file", "list_dir", "grep_files", "find_files",
            "web_search", "web_fetch", "memory_search",
        ],
    }
}

/// preset 的「运行规则」部分（系统提示词）
fn preset_prompt(mode: &str) -> String {
    let common = "【运行规则】\n\
        1. 先想清楚再动手，逐步调用工具，每轮基于工具结果决定下一步（最多 8 轮）。\n\
        2. 简单子任务直接完成，不要过度拆解。\n\
        3. 完成后输出最终汇报，简洁、要点式、中文。\n\
        4. 你是子 Agent：只处理被委派的子任务，不要发散去做任务之外的事。";
    match mode {
        "plan" => format!(
            "【角色】规划子 Agent（plan 档）。你只负责制定执行计划：可以读文件、搜索代码、联网查资料来了解现状，但【禁止】修改任何文件或执行命令（你没有写工具，也不要尝试）。\n\
             【要求】输出结构化计划：\n\
             1) 目标拆解（分几步）\n\
             2) 每一步具体操作（涉及哪些文件，写绝对/相对路径）\n\
             3) 风险与注意事项\n\
             只给计划，不要给完整代码实现。\n\n{}",
            common
        ),
        "build" => format!(
            "【角色】执行子 Agent（build 档）。你负责动手完成任务：可以读写文件、执行命令。\n\
             高危操作（写文件/执行命令）会由系统弹窗让用户审批：直接调用工具即可，不要用文字请求批准；若用户点取消，工具会返回错误，你据此调整方案。\n\n{}",
            common
        ),
        _ => format!(
            "【角色】调研子 Agent（general 档）。你只负责收集信息与回答：可以读文件、搜索代码、联网查资料，但【禁止】修改任何文件或执行命令（你没有写工具，也不要尝试）。\n\
             【要求】输出简明扼要的调研结论（要点式），供主 Agent 直接采用。\n\n{}",
            common
        ),
    }
}

/// mode 的中文标签（trace 图上显示用）
fn mode_label(mode: &str) -> &'static str {
    match mode {
        "plan" => "规划",
        "build" => "执行",
        _ => "调研",
    }
}

/// 主 Agent 工具表里的 delegate_agent 定义
pub fn delegate_agent_tool_def() -> serde_json::Value {
    serde_json::json!({
        "type": "function",
        "function": {
            "name": "delegate_agent",
            "description": "把一个独立子任务委派给子 Agent 执行，并返回其汇报结果。适合把复杂任务拆解后分头推进：调研类用 general、制定方案用 plan、动手改代码/执行用 build。子 Agent 拥有自己的工具循环（最多 8 轮），高危操作同样受用户审批。",
            "parameters": {
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": ["general", "plan", "build"],
                        "description": "子 Agent 档位：general=调研(只读)、plan=规划(只读,输出计划)、build=执行(可写文件/执行命令)"
                    },
                    "task": {"type": "string", "description": "委派给子 Agent 的完整子任务描述（自包含，含目标、范围、验收标准）"},
                    "context": {"type": "string", "description": "可选：主 Agent 已掌握的背景信息，帮助子 Agent 少走弯路"}
                },
                "required": ["mode", "task"]
            }
        }
    })
}

/// 子 Agent 根 trace 节点（running）
fn emit_subagent_node(window: &tauri::Window, sub_node_id: &str, parent_node_id: &str,
                      session_id: &str, round: u32, mode: &str, task: &str, status: &str,
                      duration_ms: Option<u64>) {
    emit_trace_node(window, &TraceNode {
        id: sub_node_id.to_string(),
        parent_id: Some(parent_node_id.to_string()),
        session_id: session_id.to_string(),
        role: "subagent".into(),
        name: Some(format!("子Agent·{}", mode_label(mode))),
        input: Some(task.to_string()),
        output: None,
        duration_ms,
        is_sidechain: true,
        round,
        status: status.to_string(),
    });
}

/// 运行一个子 Agent：非流式多轮工具循环，返回最终汇报（作为 tool result 回给主 Agent）
#[allow(clippy::too_many_arguments)]
pub async fn run_subagent(
    window: &tauri::Window,
    db: &Database,
    tool_id: &str,
    session_id: &str,
    sub_node_id: &str,    // 子 Agent 根节点 id（= sub-<tool_call_id>）
    parent_node_id: &str, // 挂靠节点（= 主循环 delegate_agent 工具节点 id）
    round: u32,
    mode: &str,
    task: &str,
    context: Option<&str>,
) -> String {
    let t0 = std::time::Instant::now();
    let mode = if matches!(mode, "general" | "plan" | "build") { mode } else { "general" };

    log::info!("[subagent] start mode={} task_len={} session={}", mode, task.len(), session_id);

    // 子 Agent 根节点（执行中）
    emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "running", None);

    // ===== 读取 provider 配置（与主 Agent 同源） =====
    let config = match db.get_tool_api_config(tool_id) {
        Ok(c) => c,
        Err(e) => {
            emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
            return format!("【子Agent 启动失败】读取 API 配置失败：{}", e);
        }
    };
    let api_key = match config["api_key"].as_str() {
        Some(k) if !k.is_empty() => k.to_string(),
        _ => {
            emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
            return "【子Agent 启动失败】缺少 api_key 配置".into();
        }
    };
    let base_url = config["base_url"].as_str().unwrap_or("").to_string();
    let model = config["model"].as_str().unwrap_or("").to_string();
    if base_url.is_empty() || model.is_empty() {
        emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
        return "【子Agent 启动失败】缺少 base_url / model 配置".into();
    }
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let supports_fc = super::chat::model_supports_function_calling(&model);

    // ===== 组装子 Agent 上下文（系统提示 + 任务） =====
    let workdir = harness_tools::resolve_workdir(db);
    let mut system_prompt = format!(
        "{}\n\n【环境】\n工作目录：{}\n当前时间：{}",
        preset_prompt(mode),
        workdir.display(),
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
    );
    if let Some(ctx) = context {
        if !ctx.trim().is_empty() {
            system_prompt.push_str(&format!("\n\n【主 Agent 提供的背景信息】\n{}", ctx));
        }
    }

    let mut messages: Vec<serde_json::Value> = vec![
        serde_json::json!({"role": "system", "content": system_prompt}),
        serde_json::json!({"role": "user", "content": format!("子任务：{}", task)}),
    ];

    // ===== 工具表：按 mode 过滤内置工具（不含 delegate_agent → 不可再委派） =====
    let allowed = allowed_tools(mode);
    let mut tools_json: Vec<serde_json::Value> = harness_tools::builtin_tool_defs()
        .into_iter()
        .filter(|def| {
            def["function"]["name"].as_str()
                .map(|n| allowed.contains(&n))
                .unwrap_or(false)
        })
        .collect();

    // Phase 4 C：注入 MCP 工具定义（与 chat.rs 主 Agent 一致），使子 Agent 也能调用 MCP 工具。
    {
        let mcp_reg = window.app_handle().state::<crate::mcp_client::McpRegistry>();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(25), mcp_reg.refresh(db)).await;
        let mcp_defs = mcp_reg.cached_tool_defs().await;
        if !mcp_defs.is_empty() {
            log::info!("[subagent] 注入 {} 个 MCP 工具到子 Agent 工具表", mcp_defs.len());
        }
        tools_json.extend(mcp_defs);
    }
    // Phase 4 B：注入外部插件工具定义
    {
        let ext_reg = crate::commands::external_plugin::ext_registry();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(25), ext_reg.refresh()).await;
        let ext_defs = ext_reg.cached_tool_defs().await;
        if !ext_defs.is_empty() {
            log::info!("[subagent] 注入 {} 个外部插件工具到子 Agent 工具表", ext_defs.len());
        }
        tools_json.extend(ext_defs);
    }

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
            return format!("【子Agent 启动失败】创建 HTTP 客户端失败：{}", e);
        }
    };

    let mut total_tool_calls: usize = 0;
    let mut usage_in: i64 = 0;
    let mut usage_out: i64 = 0;
    let mut final_reply = String::new();
    // P1：子 Agent 循环检测 + token 预算
    let mut recent_calls: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut loop_warned = false;
    let mut budget_warned = false;

    for sr in 0..SUB_MAX_ROUNDS {
        // 用户点「停止」→ 子 Agent 一并中止
        if super::chat::is_stop_requested(session_id) {
            log::info!("[subagent] stopped by user at round {}", sr + 1);
            emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
            return "【子Agent 被用户中止】未完成，主 Agent 请勿基于本结果继续，等待用户指示。".into();
        }

        let mut body = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": false,
        });
        if supports_fc && !tools_json.is_empty() {
            body["tools"] = serde_json::Value::Array(tools_json.clone());
            body["tool_choice"] = serde_json::json!("auto");
        }

        // P1a: 带指数退避的重试（网络错误/429/5xx）
        let resp = match super::chat::post_chat_with_retry(&client, &url, &api_key, &body, 2, &session_id).await {
            Ok(r) => r,
            Err(e) => {
                emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
                return format!("【子Agent 请求失败（第 {} 轮）】：{}", sr + 1, e);
            }
        };
        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".into());
            emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
            return format!("【子Agent API 错误（第 {} 轮）】：{}", sr + 1, err_text);
        }

        let data: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
                return format!("【子Agent 响应解析失败】：{}", e);
            }
        };

        if let Some(u) = data.get("usage") {
            usage_in += u.get("prompt_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
            usage_out += u.get("completion_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
        }

        let message = data.get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let content = message.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();
        let tool_calls: Vec<(String, String, String)> = message.get("tool_calls")
            .and_then(|t| t.as_array())
            .map(|arr| arr.iter().filter_map(|tc| {
                let id = tc.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let name = tc.get("function").and_then(|f| f.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_string();
                let args = tc.get("function").and_then(|f| f.get("arguments")).and_then(|a| a.as_str()).unwrap_or("").to_string();
                if name.is_empty() { None } else { Some((id, name, args)) }
            }).collect())
            .unwrap_or_default();

        // 无工具调用 → 子 Agent 循环结束
        if tool_calls.is_empty() {
            final_reply = content;
            break;
        }

        log::info!("[subagent] round {}: {} tool calls", sr + 1, tool_calls.len());

        // assistant 消息（含 tool_calls）入历史
        messages.push(serde_json::json!({
            "role": "assistant",
            "content": content.trim(),
            "tool_calls": tool_calls.iter().map(|(id, name, args)| {
                serde_json::json!({
                    "id": id,
                    "type": "function",
                    "function": {"name": name, "arguments": args}
                })
            }).collect::<Vec<_>>()
        }));

        // 执行每个工具（sidechain trace + 持久化 activity）
        for (i, (tc_id, tc_name, tc_args)) in tool_calls.iter().enumerate() {
            if super::chat::is_stop_requested(session_id) {
                emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "error", Some(t0.elapsed().as_millis() as u64));
                return "【子Agent 被用户中止】未完成。".into();
            }

            let tool_t0 = std::time::Instant::now();
            let args_val: serde_json::Value = serde_json::from_str(tc_args).unwrap_or(serde_json::json!({}));
            // P3 v1.1：经 Plugin 注册表统一分发（子 Agent 仅用内置工具）
            let result = super::plugin::execute_via_registry(tc_name, window, db, args_val).await;
            total_tool_calls += 1;

            // 通知前端：子 Agent 正在执行工具（状态条实时跟进；name 带 sub:<mode>: 前缀便于区分）
            let _ = window.emit("tool_exec", serde_json::json!({
                "round": round,
                "name": format!("sub:{}:{}", mode, tc_name),
                "arguments": tc_args,
                "result_preview": result.chars().take(300).collect::<String>(),
            }));

            // sidechain 工具节点（挂子 Agent 根节点下）
            let status = if result.starts_with("用户拒绝了") {
                "denied"
            } else if result.contains("失败") || result.contains("错误") || result.contains("被拒绝") {
                "error"
            } else {
                "ok"
            };
            emit_trace_node(window, &TraceNode {
                id: format!("{}-t{}", sub_node_id, sr * 16 + i),
                parent_id: Some(sub_node_id.to_string()),
                session_id: session_id.to_string(),
                role: "tool".into(),
                name: Some(tc_name.clone()),
                input: Some(tc_args.clone()),
                output: Some(result.clone()),
                duration_ms: Some(tool_t0.elapsed().as_millis() as u64),
                is_sidechain: true,
                round,
                status: status.to_string(),
            });

            // 持久化到 chat_tool_activity（名字带 sub:<mode>: 前缀，重启后工具活动面板可回看）
            let preview: String = result.chars().take(300).collect();
            let _ = db.log_tool_activity(session_id, round as i64, &format!("sub:{}:{}", mode, tc_name), tc_args, &preview);

            messages.push(serde_json::json!({
                "role": "tool",
                "tool_call_id": tc_id,
                "content": result
            }));
        }

        // P1: 子 Agent 循环检测——重复调用则注入收敛提示，持续则强制收尾
        for (_, tc_name, tc_args) in &tool_calls {
            let sig = format!("{}|{}", tc_name, tc_args.chars().take(120).collect::<String>());
            recent_calls.push_back(sig);
        }
        while recent_calls.len() > 8 {
            recent_calls.pop_front();
        }
        if super::chat::detect_tool_loop(&recent_calls) {
            if !loop_warned {
                loop_warned = true;
                log::warn!("[subagent] 检测到工具重复调用，注入收敛提示");
                messages.push(serde_json::json!({
                    "role": "system",
                    "content": "【系统提示】检测到你在反复调用相同/相似的工具，任务可能陷入循环。请立即停止重复调用：基于已有信息总结进展并给出最终汇报；或换一种完全不同的方法。"
                }));
            } else {
                log::warn!("[subagent] 循环持续，强制收尾");
                break;
            }
        }

        // P1: 子 Agent token 预算
        if usage_in + usage_out > SUB_MAX_TOKENS {
            if !budget_warned {
                budget_warned = true;
                log::warn!("[subagent] token 预算用尽（{}），注入收敛提示", usage_in + usage_out);
                messages.push(serde_json::json!({
                    "role": "system",
                    "content": format!("【系统提示】Token 预算（{}）已用尽，请立即基于已有结果总结并结束，不要再调用任何工具。", SUB_MAX_TOKENS)
                }));
            } else {
                log::warn!("[subagent] token 预算超限，强制收尾");
                break;
            }
        }

        // 跑满轮次仍没收敛：带上提示再问一轮收敛
        if sr == SUB_MAX_ROUNDS - 1 {
            final_reply = content;
        }
    }

    // 收尾：子 Agent 根节点定稿
    emit_subagent_node(window, sub_node_id, parent_node_id, session_id, round, mode, task, "ok", Some(t0.elapsed().as_millis() as u64));

    if final_reply.trim().is_empty() {
        final_reply = "（子Agent 未产出最终汇报）".into();
    }

    log::info!("[subagent] done mode={} tools={} elapsed={}s", mode, total_tool_calls, t0.elapsed().as_secs());

    format!(
        "【子Agent({}) 汇报｜工具调用 {} 次｜耗时 {} 秒｜token {}+{}】\n\n{}",
        mode_label(mode), total_tool_calls, t0.elapsed().as_secs(), usage_in, usage_out, final_reply.trim()
    )
}
