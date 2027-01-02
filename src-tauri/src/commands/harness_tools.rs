// Harness 工具运行时：内置文件/Shell 工具 + 权限门控
// 供 chat.rs 的 N 轮 Agent 循环调用；技能(skill_*)不走此模块

use crate::db::Database;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::{Mutex, OnceLock};
use tauri::Emitter;
use tauri::Manager;
use tokio::sync::oneshot;

// ===== 设置键 =====
pub const KEY_PERM_MODE: &str = "harness_permission_mode"; // ask | once | auto
pub const KEY_WORKDIR: &str = "harness_workdir";
/// 细粒度权限策略（JSON）：{"read": "auto"|"ask", "write": ..., "command": ...}
pub const KEY_PERM_POLICY: &str = "harness_perm_policy";
/// 用户自定义命令禁用关键字（逗号/换行/空格分隔），叠加在硬编码高危黑名单之上
pub const KEY_CMD_DENY: &str = "harness_cmd_deny";

/// 权限审批等待上限（超时视为拒绝）
const PERMISSION_TIMEOUT_SECS: u64 = 60;
/// 工具输出截断上限
pub(crate) const MAX_OUTPUT_CHARS: usize = 30_000;
pub(crate) const COMMAND_MAX_OUTPUT_CHARS: usize = 8_000;
/// grep 递归搜索的单文件大小上限与匹配数上限
pub(crate) const GREP_MAX_FILE_BYTES: u64 = 1_000_000;
pub(crate) const GREP_MAX_MATCHES: usize = 50;
/// find_files 按文件名搜索的最多返回条数
pub(crate) const FIND_MAX_RESULTS: usize = 100;
/// web_fetch 最大响应字节与返回文本上限字符
pub(crate) const WEB_FETCH_MAX_BYTES: u64 = 2_000_000;
pub(crate) const WEB_FETCH_MAX_CHARS: usize = 4_000;
/// web_search 最多返回结果条数
pub(crate) const WEB_SEARCH_MAX_RESULTS: usize = 8;
/// 搜索防循环：会话内搜索次数上限与重复查询缓存条数上限
pub(crate) const SEARCH_COUNT_MAX: usize = 8;
pub(crate) const SEARCH_CACHE_MAX: usize = 20;
pub(crate) static SEARCH_COUNT: AtomicUsize = AtomicUsize::new(0);
pub(crate) static SEARCH_CACHE: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());

/// 搜索防循环：规范化查询词（去空白、转小写）
pub(crate) fn search_cache_key(q: &str) -> String {
    q.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
/// 写文件前自动备份目录名（工作目录下）
const BACKUP_DIR_NAME: &str = ".harness-backup";
/// diff 预览的极大行数（超过则降级为摘要）
const DIFF_MAX_LINES: usize = 300;

// ===== 权限审批：挂起的请求注册表 =====

type PendingMap = dashmap::DashMap<String, oneshot::Sender<bool>>;

fn pending_permissions() -> &'static PendingMap {
    static PENDING: OnceLock<PendingMap> = OnceLock::new();
    PENDING.get_or_init(|| PendingMap::new())
}

/// 当前任务所属会话：由 stream_chat 在最外层 scope 注入，
/// 沿 async 调用链透传到权限门控，使多会话并行时审批弹窗只归属发起会话。
tokio::task_local! {
    pub(crate) static CURRENT_SESSION_ID: String;
}

static PERM_SEQ: AtomicUsize = AtomicUsize::new(0);

/// 前端审批结果回传（由权限弹窗调用）
#[tauri::command]
pub fn resolve_permission(request_id: String, approved: bool) -> Result<(), String> {
    if let Some((_, tx)) = pending_permissions().remove(&request_id) {
        let _ = tx.send(approved);
        Ok(())
    } else {
        Err("权限请求不存在或已超时".to_string())
    }
}

// ===== Harness 设置 =====

/// 「一次性放行」模式（once）只在本应用运行期间生效：
/// 应用启动时调用本函数，把 once 重置回 ask，实现「重启即恢复逐次确认」。
pub(crate) fn reset_once_perm_mode(db: &Database) {
    if let Ok(Some(mode)) = db.get_setting(KEY_PERM_MODE) {
        if mode == "once" {
            let _ = db.set_setting(KEY_PERM_MODE, "ask");
            log::info!("[harness] once 权限模式已随启动重置为 ask（一次性放行结束）");
        }
    }
}

#[tauri::command]
pub fn get_harness_settings(db: tauri::State<'_, Database>) -> Result<serde_json::Value, String> {
    let mode = db.get_setting(KEY_PERM_MODE)?.unwrap_or_else(|| "ask".to_string());
    let workdir = db
        .get_setting(KEY_WORKDIR)?
        .unwrap_or_else(|| default_workdir().to_string_lossy().to_string());
    let policy = get_perm_policy(&db);
    let cmd_deny = db.get_setting(KEY_CMD_DENY)?.unwrap_or_default();
    Ok(serde_json::json!({
        "permission_mode": mode,
        "workdir": workdir,
        "perm_policy": policy,
        "cmd_deny": cmd_deny
    }))
}

#[tauri::command]
pub fn set_harness_settings(
    permission_mode: Option<String>,
    workdir: Option<String>,
    perm_policy: Option<String>,
    cmd_deny: Option<String>,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    if let Some(mode) = permission_mode {
        let m = mode.to_lowercase();
        if m != "auto" && m != "ask" && m != "once" {
            return Err("permission_mode 仅支持 auto / once / ask".to_string());
        }
        db.set_setting(KEY_PERM_MODE, &m)?;
    }
    if let Some(dir) = workdir {
        let p = PathBuf::from(&dir);
        if !p.is_dir() {
            return Err(format!("workdir 不是有效目录: {}", dir));
        }
        db.set_setting(KEY_WORKDIR, dir.trim_end_matches('\\').trim_end_matches('/'))?;
    }
    if let Some(p) = perm_policy {
        // 校验为合法 JSON，并按 {read,write,command} -> auto|ask 规范化后存储
        let v: serde_json::Value = serde_json::from_str(&p)
            .map_err(|e| format!("perm_policy JSON 非法: {}", e))?;
        let mut merged = default_perm_policy();
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                if k == "read" || k == "write" || k == "command" {
                    if let Some(s) = val.as_str() {
                        if s == "auto" || s == "ask" {
                            merged[k] = serde_json::json!(s);
                        }
                    }
                }
            }
        }
        db.set_setting(KEY_PERM_POLICY, &merged.to_string())?;
    }
    if let Some(d) = cmd_deny {
        db.set_setting(KEY_CMD_DENY, d.trim())?;
    }
    Ok(())
}

fn default_workdir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// 工具分类：决定细粒度权限策略的归类
pub fn tool_category(tool: &str) -> &'static str {
    // P3: MCP 工具（mcp__<server>__<tool>）执行外部动作，按 command 类权限门控
    // Phase 4 B: 外部插件工具（ext__<id>__<tool>）同理，口径与 capability.rs 的 cap_category 保持一致
    if tool.starts_with("mcp__") || tool.starts_with("ext__") {
        return "command";
    }
    match tool {
        "read_file" | "list_dir" | "grep_files" | "find_files" | "web_search" | "web_fetch"
        | "memory_search" => "read",
        "write_file" | "edit_file" | "memory_write" => "write",
        "run_command" => "command",
        _ => "write", // 未知工具默认按写处理（保守）
    }
}

fn default_perm_policy() -> serde_json::Value {
    serde_json::json!({ "read": "auto", "write": "ask", "command": "ask" })
}

pub(crate) fn get_perm_policy(db: &Database) -> serde_json::Value {
    db.get_setting(KEY_PERM_POLICY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_else(default_perm_policy)
}

pub(crate) fn resolve_workdir(db: &Database) -> PathBuf {
    db.get_setting(KEY_WORKDIR)
        .ok()
        .flatten()
        .map(PathBuf::from)
        .unwrap_or_else(default_workdir)
}

// ===== 权限检查 =====

/// 对危险工具（写文件/改文件/执行命令）做权限门控。
/// - auto: 直接放行
/// - ask:  emit permission_request，挂起等前端 resolve_permission，超时拒绝
/// extra: 附加字段（如 diff 预览、备份路径），随 permission_request 一起发给前端
pub(crate) async fn check_permission(
    window: &tauri::Window,
    db: &Database,
    tool: &str,
    summary: &str,
    extra: Option<serde_json::Value>,
) -> bool {
    // Phase 2：硬拒绝（用户在「能力权限」面板显式关闭的能力）优先级最高，
    // 判定必须早于全局 auto/once —— 否则一旦切换到自动模式，硬拒绝形同虚设，
    // 用户在面板里关掉 shell.exec / mcp.use 却仍会被自动执行。
    if let super::capability::Decision::Deny = super::capability::decide(tool, db) {
        log::info!(
            "[harness] capability 硬拒绝（工具={}），优先于全局权限模式",
            tool
        );
        return false;
    }

    let mode = db
        .get_setting(KEY_PERM_MODE)
        .ok()
        .flatten()
        .unwrap_or_else(|| "ask".to_string());

    if mode == "auto" || mode == "once" {
        return true;
    }

    // 分类策略路由：Allow 直接放行，Ask 走下方弹窗确认
    //（Deny 已在上方提前拦截，此处分支为防御性保留）。
    match super::capability::decide(tool, db) {
        super::capability::Decision::Allow => {
            log::info!("[harness] capability 策略放行（工具={}）", tool);
            return true;
        }
        super::capability::Decision::Deny => {
            log::info!("[harness] capability 硬拒绝（工具={}）", tool);
            return false;
        }
        super::capability::Decision::Ask => {
            // 继续走下方弹窗确认
        }
    }

    let session_id = CURRENT_SESSION_ID.try_with(|s| s.clone()).unwrap_or_default();
    let seq = PERM_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let request_id = format!("perm_{}_{}", chrono::Utc::now().timestamp_millis(), seq);
    let t0 = std::time::Instant::now();
    let (tx, rx) = oneshot::channel();
    pending_permissions().insert(request_id.clone(), tx);

    let mut payload = serde_json::json!({
        "id": request_id,
        "session_id": session_id,
        "tool": tool,
        "summary": summary,
        "timeout_secs": PERMISSION_TIMEOUT_SECS,
    });
    if let Some(extra) = extra {
        if let Some(obj) = extra.as_object() {
            for (k, v) in obj {
                payload[k] = v.clone();
            }
        }
    }
    let _ = window.emit("permission_request", payload);
    log::info!("[harness] permission request {} for {}: {}", request_id, tool, summary);

    let result = tokio::time::timeout(
        std::time::Duration::from_secs(PERMISSION_TIMEOUT_SECS),
        rx,
    )
    .await;

    let approved = match result {
        Ok(Ok(v)) => v,
        Ok(Err(_)) => false,     // sender dropped
        Err(_) => {
            pending_permissions().remove(&request_id);
            log::warn!("[harness] permission request {} timed out, denied", request_id);
            let _ = window.emit("permission_resolved", serde_json::json!({
                "id": request_id, "session_id": session_id, "approved": false, "reason": "timeout"
            }));
            false
        }
    };

    log::info!("[harness] permission {} resolved={} after {:.0}ms", request_id, approved, t0.elapsed().as_millis());
    let _ = window.emit("permission_resolved", serde_json::json!({
        "id": request_id, "session_id": session_id, "approved": approved
    }));
    approved
}

// ===== 内置工具定义 =====

pub fn builtin_tool_defs() -> Vec<serde_json::Value> {
    use serde_json::json;
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "读取本地文本文件内容。路径可相对工作目录或绝对路径。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "文件路径"},
                        "offset": {"type": "integer", "description": "起始行号(1-based)，可选"},
                        "limit": {"type": "integer", "description": "最多读取行数，可选"}
                    },
                    "required": ["path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "写入/覆盖本地文件（会自动创建父目录）。危险操作，需用户批准。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "文件路径"},
                        "content": {"type": "string", "description": "完整文件内容"}
                    },
                    "required": ["path", "content"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "精确替换文件中的一段文本。old_string 必须与文件内容完全一致且唯一。危险操作，需用户批准。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "文件路径"},
                        "old_string": {"type": "string", "description": "要替换的原文本"},
                        "new_string": {"type": "string", "description": "替换后的新文本"}
                    },
                    "required": ["path", "old_string", "new_string"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "列出目录内容（文件名、类型、大小）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "目录路径，默认工作目录"}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "grep_files",
                "description": "在目录下递归正则搜索文本文件（自动跳过 .git/node_modules/target 等）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "pattern": {"type": "string", "description": "正则表达式"},
                        "path": {"type": "string", "description": "搜索根目录，默认工作目录"},
                        "glob": {"type": "string", "description": "文件名过滤，如 *.rs，可选"}
                    },
                    "required": ["pattern"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "在工作目录执行 shell 命令（Windows: cmd /C），返回 stdout+stderr。危险操作，需用户批准。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "description": "要执行的命令"},
                        "timeout_secs": {"type": "integer", "description": "超时秒数，默认 60，上限 300"}
                    },
                    "required": ["command"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "find_files",
                "description": "在目录下按文件名关键词递归搜索（不区分大小写，自动跳过 .git/node_modules/target/dist 等）。用于找文件，如找 App.tsx。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "文件名关键词，如 app 或 tsx"},
                        "path": {"type": "string", "description": "搜索根目录，默认工作目录"}
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "联网搜索互联网，返回标题+链接+摘要列表。只读操作，无需审批。仅在需要实时外部信息（新闻、API 文档、最新版本、陌生名词）时使用；本地代码/文件/命令问题请优先用 find_files / grep_files / read_file / list_dir，不要用搜索。一次搜索后请直接基于结果回答，不要用相似关键词反复搜索。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "搜索关键词"}
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "web_fetch",
                "description": "抓取一个网页（http/https）并返回正文文本。只读操作，无需审批；自动拒绝内网/本地地址。仅在 web_search 结果需要查看详情时使用，不要用它替代搜索或反复抓取同类页面。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "完整 URL，如 https://example.com/page"}
                    },
                    "required": ["url"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "memory_search",
                "description": "语义搜索长期记忆库（含技能知识库）。输入自然语言查询，返回最相关的若干条记忆片段（含来源标注）。当用户问到过往偏好、项目约定、或『有没有技能能做 X』时使用。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "查询文本"},
                        "top_k": {"type": "integer", "description": "返回条数，默认 5"}
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "memory_write",
                "description": "把一条事实写入长期记忆向量库（跨会话持久化、语义可召回）。当用户在对话中透露了值得长期记住的偏好/约定/习惯时使用。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "fact": {"type": "string", "description": "要记住的事实，一句话"}
                    },
                    "required": ["fact"]
                }
            }
        }),
    ]
}

/// P3: 执行 MCP 工具（工具名格式 `mcp__<server_id>__<tool_name>`）。
/// 按 command 类权限门控（执行外部动作，ask 模式下需用户确认），
/// 经 McpRegistry 按需重连对应 server 并调用，返回文本结果。
pub async fn execute_mcp_tool(
    window: &tauri::Window,
    db: &Database,
    name: &str,
    args: &serde_json::Value,
) -> String {
    let parts: Vec<&str> = name.split("__").collect();
    if parts.len() < 3 || parts[0] != "mcp" {
        return format!("非法的 MCP 工具名: {}", name);
    }
    let server_id = parts[1].to_string();
    let tool_name = parts[2..].join("__");
    let summary = format!("调用 MCP 工具 {}（server: {}）", tool_name, server_id);
    if !check_permission(window, db, name, &summary, None).await {
        return "用户拒绝了本次 MCP 工具调用。".to_string();
    }
    let reg = window.app_handle().state::<crate::mcp_client::McpRegistry>();
    match reg.call_tool(db, name, args.clone()).await {
        Ok(s) => s,
        Err(e) => format!("MCP 工具调用失败: {}", e),
    }
}

// ===== 工具执行 =====

/// 路径沙箱：解析并校验路径，越出工作目录则拒绝。
/// 返回 Ok(规范化绝对路径) 或 Err(拒绝原因)。所有文件工具必须先过此关。
pub(crate) fn resolve_path(workdir: &Path, p: &str) -> Result<PathBuf, String> {
    let trimmed = p.trim();
    if trimmed.is_empty() {
        return Ok(workdir.to_path_buf());
    }
    let expanded = if trimmed.starts_with('~') {
        if let Some(home) = dirs::home_dir() {
            home.join(trimmed.trim_start_matches('~').trim_start_matches('/').trim_start_matches('\\'))
        } else {
            PathBuf::from(trimmed)
        }
    } else {
        PathBuf::from(trimmed)
    };
    let candidate = if expanded.is_absolute() {
        expanded
    } else {
        workdir.join(expanded)
    };

    // 1) 词法规范化：先解析 . / .. 组件，杜绝 workdir/../外部 逃逸
    let candidate = lexical_normalize(&candidate);
    // 2) 尽力做真实路径规范化（存在→canonicalize；不存在→最近祖先 canonicalize + 拼接）
    let normalized = canonicalize_lenient(&candidate)?;
    // 3) 沙箱判定：必须在工作目录内部（或显式白名单）
    let wd_norm = canonicalize_lenient(workdir)?;
    let inside = normalized.starts_with(&wd_norm);
    if !inside && !is_whitelisted_extra(&normalized) {
        return Err(format!(
            "路径越出沙箱（仅允许访问工作目录 {} 内），已拒绝: {}",
            display_path(&wd_norm),
            display_path(&normalized)
        ));
    }
    Ok(normalized)
}

/// 词法规范化：解析 . 与 .. 组件（不访问文件系统）。
/// 绝对路径开头有盘符+根目录保护，ParentDir 不会越过根。
fn lexical_normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out: Vec<std::ffi::OsString> = Vec::new();
    for comp in p.components() {
        match comp {
            Component::Prefix(pre) => out.push(pre.as_os_str().to_os_string()),
            Component::RootDir => out.push(std::ffi::OsString::from("\\")),
            Component::CurDir => {}
            Component::ParentDir => {
                if out.len() > 1 {
                    out.pop();
                }
            }
            Component::Normal(c) => out.push(c.to_os_string()),
        }
    }
    let mut pb = PathBuf::new();
    for o in out {
        pb.push(o);
    }
    pb
}

/// 尽力规范化路径：存在则 canonicalize（解析符号链接/大小写）；不存在则逐级向上
/// 找最近的已存在祖先做 canonicalize，再拼接缺失部分。返回失败时给出错误文本。
fn canonicalize_lenient(p: &Path) -> Result<PathBuf, String> {
    if let Ok(c) = std::fs::canonicalize(p) {
        return Ok(c);
    }
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p;
    loop {
        match cur.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                match std::fs::canonicalize(parent) {
                    Ok(cp) => {
                        let mut result = cp;
                        for seg in missing.iter().rev() {
                            result.push(seg);
                        }
                        return Ok(result);
                    }
                    Err(_) => {
                        if let Some(name) = cur.file_name() {
                            missing.push(name.to_os_string());
                        }
                        cur = parent;
                    }
                }
            }
            _ => break,
        }
    }
    Err(format!("无法解析路径: {}", p.display()))
}

/// 白名单扩展点：默认为空，后续可按需放行某些只读目录（如 %TEMP%）
fn is_whitelisted_extra(_p: &Path) -> bool {
    false
}

/// 显示路径：去掉 Windows canonicalize 产生的 \\?\ 长路径前缀
pub(crate) fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    match s.strip_prefix("\\\\?\\") {
        Some(stripped) => stripped.to_string(),
        None => s.to_string(),
    }
}

pub(crate) fn truncate_output(s: &str) -> String {
    truncate_output_with(s, MAX_OUTPUT_CHARS)
}

pub(crate) fn truncate_output_with(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}\n\n... [输出已截断，共 {} 字符，显示前 {} 字符]", s, s.len(), max)
    }
}

/// 高危命令黑名单：命中即拦截（无论 auto/ask 权限模式）。
/// 按命令分隔符切段后，先查命令名黑名单，再查危险用法组合，
/// 最后叠加用户自定义禁用名单（user_deny，逗号/换行/空格分隔）。
pub(crate) fn check_command_blacklist(cmd: &str, user_deny: &str) -> Option<String> {
    let lower = cmd.to_lowercase();
    let segments: Vec<&str> = lower
        .split(['&', '|', ';', '\n', '\r'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    for seg in &segments {
        // 提取命令名：去引号、去路径前缀、去 .exe
        let first = seg.split_whitespace().next().unwrap_or("");
        let name = first
            .trim_matches('"')
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(first)
            .trim_end_matches(".exe");

        let reason = match name {
            "format" | "fdisk" | "mkfs" | "diskpart" => "磁盘格式化/分区操作",
            "bcdedit" => "系统引导配置修改",
            "shutdown" | "reboot" => "关机/重启",
            "takeown" => "文件所有权夺取",
            "vssadmin" => "卷影副本管理",
            "wbadmin" => "系统备份/恢复",
            "sdelete" => "安全擦除工具",
            "cipher" => "加密/擦除工具",
            "deltree" | "del" | "erase" | "rd" | "rmdir" => "删除操作（不可逆，请用户手动处理）",
            _ => "",
        };
        if !reason.is_empty() {
            return Some(reason.to_string());
        }

        // 危险用法组合
        if ["reg delete", "reg add", "reg update", "reg import", "reg save", "reg restore"]
            .iter()
            .any(|k| seg.contains(k))
        {
            return Some("注册表写操作".to_string());
        }
        if ["net user", "net localgroup", "net share", "net accounts"]
            .iter()
            .any(|k| seg.contains(k))
        {
            return Some("账户/共享管理".to_string());
        }
        if seg.contains("icacls")
            && ["/grant", "/deny", "/remove", "/setowner"]
                .iter()
                .any(|k| seg.contains(k))
        {
            return Some("文件权限修改".to_string());
        }
        if ["sc create", "sc delete", "sc config", "sc stop", "sc start"]
            .iter()
            .any(|k| seg.contains(k))
        {
            return Some("服务管理".to_string());
        }
        if ["rm -rf", "rm -r ", "rm -f ", " -recurse", "remove-item"]
            .iter()
            .any(|k| seg.contains(k))
        {
            return Some("递归删除".to_string());
        }
        if seg.starts_with("powershell") || seg.starts_with("pwsh") {
            if ["-enc", "encodedcommand", "-command", " -c ", "-windowstyle", "hidden", "iex", "invoke-expression"]
                .iter()
                .any(|k| seg.contains(k))
            {
                return Some("PowerShell 隐藏/内联执行".to_string());
            }
        }
    }

    // 用户自定义禁用名单：叠加在硬编码高危黑名单之上
    let deny_keywords: Vec<String> = user_deny
        .split(|c| c == ',' || c == '\n' || c == '\r' || c == ' ' || c == '\t' || c == ';')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if !deny_keywords.is_empty() {
        for seg in &segments {
            if deny_keywords.iter().any(|k| seg.contains(k.as_str())) {
                return Some(format!("命中用户禁用命令名单（{}）", deny_keywords.join("/")));
            }
        }
    }
    None
}

pub(crate) fn glob_filter(glob: &str) -> Option<String> {
    // 极简 glob：仅支持 *.ext 形式，转为子串匹配
    if glob.is_empty() {
        return None;
    }
    if let Some(stripped) = glob.strip_prefix("*.") {
        Some(format!(".{}", stripped))
    } else {
        Some(glob.to_string())
    }
}

/// 递归遍历文件（跳过常见无关节点），最多访问 5000 个文件防止失控
pub(crate) fn walk_files(root: &Path, f: &mut dyn FnMut(&Path)) {
    const MAX_FILES: usize = 5000;
    let mut visited = 0usize;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if visited >= MAX_FILES {
            return;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.filter_map(|e| e.ok()) {
            if visited >= MAX_FILES {
                return;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" || name == "node_modules" || name == "target" || name == "dist" || name == ".venv" || name == BACKUP_DIR_NAME {
                continue;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                stack.push(path);
            } else {
                visited += 1;
                f(&path);
            }
        }
    }
}

// ===== 写前备份 + diff 预览 =====

/// 文件已存在时，把原内容备份到 <workdir>/.harness-backup/<时间戳>/<相对路径>。
/// 返回 (备份路径, 原文件内容)；文件不存在返回 (None, None)。
pub(crate) fn backup_for_write(workdir: &Path, full: &Path) -> Result<(Option<PathBuf>, Option<String>), String> {
    if !full.exists() {
        return Ok((None, None));
    }
    let old = std::fs::read_to_string(full)
        .map_err(|e| format!("读取原文件失败 {}: {}", display_path(full), e))?;
    let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S%3f").to_string();
    let rel = full.strip_prefix(workdir).unwrap_or(full);
    let target = workdir.join(BACKUP_DIR_NAME).join(&ts).join(rel);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建备份目录失败: {}", e))?;
    }
    std::fs::write(&target, &old).map_err(|e| format!("备份原文件失败: {}", e))?;
    Ok((Some(target), Some(old)))
}

/// 行级 LCS diff，输出类 unified 文本（- 删除 / + 新增 / 空格 上下文）。
/// 行数或 diff 体过大时降级为摘要，避免拖垮审批弹窗。
pub(crate) fn make_diff(old: &str, new: &str) -> String {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let (m, n) = (old_lines.len(), new_lines.len());
    if m == 0 && n == 0 {
        return "（无变化）".to_string();
    }
    if m > DIFF_MAX_LINES || n > DIFF_MAX_LINES {
        return format!("（文件较大：旧 {} 行 → 新 {} 行，跳过详细 diff）", m, n);
    }
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old_lines[i] == new_lines[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut out: Vec<String> = Vec::with_capacity(m + n);
    let (mut i, mut j) = (0usize, 0usize);
    while i < m && j < n {
        if old_lines[i] == new_lines[j] {
            out.push(format!(" {}", old_lines[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(format!("-{}", old_lines[i]));
            i += 1;
        } else {
            out.push(format!("+{}", new_lines[j]));
            j += 1;
        }
    }
    while i < m {
        out.push(format!("-{}", old_lines[i]));
        i += 1;
    }
    while j < n {
        out.push(format!("+{}", new_lines[j]));
        j += 1;
    }
    const DIFF_SHOW_LINES: usize = 250;
    let shown = out.len().min(DIFF_SHOW_LINES);
    let body = out[..shown].join("\n");
    if out.len() > DIFF_SHOW_LINES {
        format!("{} 处变更，显示前 {} 行:\n{}", out.len(), shown, body)
    } else {
        format!("{} 处变更:\n{}", out.len(), body)
    }
}

// ===== 联网工具：web_search / web_fetch =====

/// 解析 Bing 搜索结果页（cn.bing.com/search），提取 标题/链接/摘要
pub(crate) fn parse_bing_results(html: &str, max: usize) -> String {
    fn item_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r#"<li class="b_algo"[\s\S]*?</li>"#).unwrap())
    }
    fn link_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r#"<h2[^>]*>[\s\S]*?<a[^>]+href="([^"]+)"[^>]*>([\s\S]*?)</a>[\s\S]*?</h2>"#).unwrap())
    }
    fn cap_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r#"<p[^>]*>([\s\S]*?)</p>"#).unwrap())
    }

    let mut out: Vec<String> = Vec::new();
    for m in item_re().find_iter(html) {
        if out.len() >= max {
            break;
        }
        let block = m.as_str();
        let (title, link) = match link_re().captures(block) {
            Some(c) => (strip_html(&c[2]).trim().to_string(), c[1].to_string()),
            None => continue,
        };
        let snippet = cap_re()
            .captures(block)
            .map(|c| strip_html(&c[1]).trim().to_string())
            .unwrap_or_default();
        let snippet = if snippet.chars().count() > 200 {
            format!("{}…", snippet.chars().take(200).collect::<String>())
        } else {
            snippet
        };
        if title.is_empty() && link.is_empty() {
            continue;
        }
        out.push(format!(
            "{}. {}\n   {}\n   {}",
            out.len() + 1,
            title,
            link,
            if snippet.is_empty() { "（无摘要）".to_string() } else { snippet }
        ));
    }
    if out.is_empty() {
        "没有搜索到结果（或页面结构解析失败，可改用 web_fetch 直接抓取）。".to_string()
    } else {
        format!("搜索结果（{} 条）:\n{}", out.len(), out.join("\n\n"))
    }
}

/// 剥离 HTML：去掉 script/style 块与标签，解码常见实体，合并空白
pub(crate) fn strip_html(s: &str) -> String {
    fn block_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r"(?is)<(script|style)[^>]*>.*?</\1>").unwrap())
    }
    fn tag_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r"(?s)<[^>]+>").unwrap())
    }
    fn ws_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r"[ \t\r\f]+").unwrap())
    }
    fn nl_re() -> &'static regex::Regex {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        RE.get_or_init(|| regex::Regex::new(r"\n{3,}").unwrap())
    }
    let without_blocks = block_re().replace_all(s, " ");
    let no_tags = tag_re().replace_all(&without_blocks, " ");
    let decoded = no_tags
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'");
    let collapsed = ws_re().replace_all(&decoded, " ");
    let clean = nl_re().replace_all(&collapsed, "\n\n");
    clean.trim().to_string()
}

/// SSRF 防护：识别内网/环回/链路本地地址。
/// 注意：仅做字面 host 判断；域名解析到内网（如 localtest.me）需 DNS 检测，暂未实现。
pub(crate) fn is_private_host(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']).to_lowercase();
    if h == "localhost" || h.ends_with(".localhost") || h == "::1" {
        return true;
    }
    if h.starts_with("fe80:") || h.starts_with("fc") || h.starts_with("fd") || h.starts_with("0.") {
        return true;
    }
    if h.contains(':') {
        return false; // 其余 IPv6 一律放行
    }
    let nums: Vec<u32> = h.split('.').filter_map(|p| p.parse::<u32>().ok()).collect();
    if nums.len() == 4 {
        let (a, b) = (nums[0], nums[1]);
        if a == 10
            || a == 127
            || (a == 192 && b == 168)
            || (a == 169 && b == 254)
            || (a == 172 && (16..=31).contains(&b))
            || (a == 100 && (64..=127).contains(&b))
        {
            return true;
        }
    }
    false
}
