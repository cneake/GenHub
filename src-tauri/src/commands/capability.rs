//! Phase 2：capability seam 权限
//!
//! 把现有 per-category（read/write/command）策略重新表达为**声明式能力模型**，
//! 作为权限决策的单一入口。行为与原分类策略等价（向后兼容），并新增
//! 按能力的「硬拒绝」（用户可在设置里配置 `capability_deny`），为更细粒度权限打基础。
//!
//! 设计来源：`docs/GENHUB_DSH_FUSION_DESIGN.md` 的 Phase 2。
//! 能力枚举：fs.read / fs.write / net.search / net.http / shell.exec / mcp.use / subagent.spawn

use crate::db::Database;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    FsRead,
    FsWrite,
    NetSearch,
    NetHttp,
    ShellExec,
    McpUse,
    SubagentSpawn,
}

impl Capability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Capability::FsRead => "fs.read",
            Capability::FsWrite => "fs.write",
            Capability::NetSearch => "net.search",
            Capability::NetHttp => "net.http",
            Capability::ShellExec => "shell.exec",
            Capability::McpUse => "mcp.use",
            Capability::SubagentSpawn => "subagent.spawn",
        }
    }
}

/// 由工具名推导所需能力（覆盖现有 tool_category 的所有工具）。
pub fn capability_for_tool(tool: &str) -> Option<Capability> {
    if tool.starts_with("mcp__") {
        return Some(Capability::McpUse);
    }
    // Phase 4 B：外部进程插件工具统一前缀 ext__<id>__<tool>。
    // 与 ExternalProcessPlugin::capabilities() 声明一致，同归 McpUse（command 类，保守 Ask）。
    // 此前缺失该映射会导致：未知工具 → Ask，用户在能力面板硬拒绝 mcp.use 也拦不住 ext 工具。
    if tool.starts_with("ext__") {
        return Some(Capability::McpUse);
    }
    match tool {
        "read_file" | "list_dir" | "grep_files" | "find_files" | "memory_search" => {
            Some(Capability::FsRead)
        }
        "web_search" => Some(Capability::NetSearch),
        "web_fetch" => Some(Capability::NetHttp),
        "write_file" | "edit_file" | "memory_write" => Some(Capability::FsWrite),
        "run_command" => Some(Capability::ShellExec),
        "delegate_agent" => Some(Capability::SubagentSpawn),
        _ => None,
    }
}

/// 能力 → 现有分类（read/write/command），用于复用 per-category 策略，向后兼容。
fn cap_category(cap: Capability) -> &'static str {
    match cap {
        Capability::FsRead | Capability::NetSearch | Capability::NetHttp => "read",
        Capability::FsWrite => "write",
        Capability::ShellExec | Capability::McpUse | Capability::SubagentSpawn => "command",
    }
}

/// 权限决策结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow, // 自动放行
    Ask,   // 走 ask 弹窗确认
    Deny,  // 硬拒绝
}

/// 用户显式硬拒绝的能力列表（设置键，值为 JSON 数组，如 ["shell.exec","mcp.use"]）。
pub const KEY_CAPABILITY_DENY: &str = "capability_deny";

fn denied_caps(db: &Database) -> Vec<String> {
    db.get_setting(KEY_CAPABILITY_DENY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .unwrap_or_default()
}

fn set_denied_caps(deny: &[String], db: &Database) -> Result<(), String> {
    let json = serde_json::to_string(deny).map_err(|e| format!("序列化失败: {}", e))?;
    db.set_setting(KEY_CAPABILITY_DENY, &json)
        .map_err(|e| format!("保存设置失败: {}", e))
}

/// 返回所有能力及其分类（供前端展示）。
#[tauri::command]
pub fn get_capabilities() -> Vec<serde_json::Value> {
    use Capability::*;
    vec![
        (FsRead, "文件读取", "read"),
        (FsWrite, "文件写入", "write"),
        (NetSearch, "网络搜索", "read"),
        (NetHttp, "HTTP 请求", "read"),
        (ShellExec, "Shell 命令", "command"),
        (McpUse, "MCP 工具", "command"),
        (SubagentSpawn, "子 Agent 委派", "command"),
    ]
    .into_iter()
    .map(|(cap, label, category)| {
        serde_json::json!({
            "key": cap.as_str(),
            "label": label,
            "category": category,
        })
    })
    .collect()
}

/// 获取当前被硬拒绝的能力列表。
#[tauri::command]
pub fn get_capability_deny(db: tauri::State<'_, Database>) -> Result<Vec<String>, String> {
    Ok(denied_caps(&db))
}

/// 设置被硬拒绝的能力列表。
#[tauri::command]
pub fn set_capability_deny(deny: Vec<String>, db: tauri::State<'_, Database>) -> Result<(), String> {
    set_denied_caps(&deny, &db)
}

/// 应用预设 profile：default / relaxed / strict。
#[tauri::command]
pub fn apply_capability_profile(profile: String, db: tauri::State<'_, Database>) -> Result<Vec<String>, String> {
    let deny: Vec<String> = match profile.as_str() {
        "strict" => vec![
            Capability::FsWrite.as_str(),
            Capability::NetHttp.as_str(),
            Capability::ShellExec.as_str(),
            Capability::McpUse.as_str(),
            Capability::SubagentSpawn.as_str(),
        ],
        "default" => vec![
            Capability::FsWrite.as_str(),
            Capability::ShellExec.as_str(),
            Capability::McpUse.as_str(),
            Capability::SubagentSpawn.as_str(),
        ],
        "relaxed" => vec![],
        _ => return Err(format!("未知 profile: {}", profile)),
    }
    .into_iter()
    .map(|s| s.to_string())
    .collect();
    set_denied_caps(&deny, &db)?;
    Ok(deny)
}

/// 基于能力模型做权限决策：
/// - 未知工具 → Ask（保守，交由下方弹窗）
/// - 用户在 `capability_deny` 中显式拒绝的能力 → Deny
/// - 否则复用现有 per-category 策略（auto → 放行，其余 → Ask）
pub fn decide(tool: &str, db: &Database) -> Decision {
    let cap = match capability_for_tool(tool) {
        Some(c) => c,
        None => return Decision::Ask,
    };
    // 硬拒绝优先于分类策略
    let denied = denied_caps(db);
    if denied.iter().any(|d| d == cap.as_str()) {
        log::info!("[capability] 能力 {} 被用户硬拒绝", cap.as_str());
        return Decision::Deny;
    }
    // 复用现有 per-category 策略（get_perm_policy 返回 {read,write,command}）
    let policy = super::harness_tools::get_perm_policy(db);
    let cat = cap_category(cap);
    if let Some(cat_mode) = policy.get(cat).and_then(|v| v.as_str()) {
        if cat_mode == "auto" {
            return Decision::Allow;
        }
    }
    Decision::Ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_tools() {
        assert_eq!(capability_for_tool("read_file"), Some(Capability::FsRead));
        assert_eq!(capability_for_tool("list_dir"), Some(Capability::FsRead));
        assert_eq!(capability_for_tool("run_command"), Some(Capability::ShellExec));
        assert_eq!(capability_for_tool("web_search"), Some(Capability::NetSearch));
        assert_eq!(capability_for_tool("web_fetch"), Some(Capability::NetHttp));
        assert_eq!(capability_for_tool("write_file"), Some(Capability::FsWrite));
        assert_eq!(capability_for_tool("edit_file"), Some(Capability::FsWrite));
        assert_eq!(capability_for_tool("mcp__fs__read"), Some(Capability::McpUse));
        assert_eq!(
            capability_for_tool("delegate_agent"),
            Some(Capability::SubagentSpawn)
        );
        assert_eq!(capability_for_tool("some_unknown_tool"), None);
    }

    #[test]
    fn cap_category_consistency() {
        assert_eq!(cap_category(Capability::FsRead), "read");
        assert_eq!(cap_category(Capability::NetSearch), "read");
        assert_eq!(cap_category(Capability::NetHttp), "read");
        assert_eq!(cap_category(Capability::FsWrite), "write");
        assert_eq!(cap_category(Capability::ShellExec), "command");
        assert_eq!(capability_for_tool("mcp__x__y").map(cap_category), Some("command"));
        assert_eq!(cap_category(Capability::SubagentSpawn), "command");
    }

    /// 外部插件工具（ext__<id>__<tool>）与 MCP 工具同归 mcp.use 能力。
    /// 此前 capability_for_tool 不识别 ext__ 前缀 → 返回 None → decide 走「未知工具 Ask」，
    /// 导致用户在能力面板硬拒绝 mcp.use 也拦不住外部插件。
    #[test]
    fn ext_tool_maps_to_mcp_capability() {
        assert_eq!(capability_for_tool("ext__demo__hello"), Some(Capability::McpUse));
        assert_eq!(
            capability_for_tool("ext__demo__hello").map(cap_category),
            capability_for_tool("mcp__fs__read").map(cap_category),
            "ext 与 mcp 工具应归入同一分类，能力面板展示与拦截口径才一致"
        );
    }

    /// Agent 调用 MCP / 外部插件工具的权限门控链路：三态 + 硬拒绝优先级。
    #[test]
    fn mcp_and_ext_tool_permission_gate() {
        let dir = std::env::temp_dir().join(format!("genhub-cap-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let db = Database::open_path(&dir.join("test.db")).expect("打开测试数据库失败");

        // 1) 默认策略 command=ask → MCP 与外部插件工具均 Ask（保守，弹窗确认）
        assert_eq!(decide("mcp__fs-test__read_text_file", &db), Decision::Ask);
        assert_eq!(decide("ext__demo__hello", &db), Decision::Ask);

        // 2) 用户在「能力权限」面板把 command 设为 auto → Allow
        db.set_setting(
            crate::commands::harness_tools::KEY_PERM_POLICY,
            r#"{"read":"auto","write":"auto","command":"auto"}"#,
        )
        .expect("写入权限策略失败");
        assert_eq!(decide("mcp__fs-test__read_text_file", &db), Decision::Allow);
        assert_eq!(decide("ext__demo__hello", &db), Decision::Allow);

        // 3) 硬拒绝 mcp.use → Deny，且优先级高于 auto 分类策略
        set_denied_caps(&["mcp.use".to_string()], &db).expect("写入硬拒绝失败");
        assert_eq!(decide("mcp__fs-test__read_text_file", &db), Decision::Deny);
        assert_eq!(decide("ext__demo__hello", &db), Decision::Deny);

        // 4) 硬拒绝只针对 mcp.use，不应误伤同属 command 类的其它能力
        assert_eq!(decide("run_command", &db), Decision::Allow);
        assert_eq!(decide("delegate_agent", &db), Decision::Allow);
    }
}
