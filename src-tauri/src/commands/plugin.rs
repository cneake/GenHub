//! Phase 3：Plugin 化内核（**v1.1**，编译期内置插件，**执行经注册表分发**）
//!
//! 设计来源：`docs/GENHUB_DSH_FUSION_DESIGN.md` 的 Phase 3。把现有工具抽象为
//! 「工具即插件」：
//! - `Plugin` trait：每个内置分组是一个 Plugin（`core_fs`/`core_shell`/`core_net`/
//!   `core_memory`/`mcp_bridge`），拥有自己的工具清单、能力声明与**执行 handler**。
//! - `ToolRegistry`：工具目录（tool → 所属插件 + 能力），是能力/审计的统一来源。
//! - `PluginHost`：持有注册表 + 插件实例单例，提供 `execute()` 统一分发。
//! - **v1.1 关键变更**：`execute_via_registry` 不再是 dead_code 委托，而是真正的
//!   主分发入口——`chat.rs` / `subagent.rs` 的工具执行全部经它走注册表 → 插件 handler。
//! - **v1.2 关键变更（工具实现体物理归位）**：各插件 handler 不再包裹
//!   `harness_tools::execute_builtin_tool`，而是 `match name` 直接调用
//!   `commands/plugins/` 下各模块的独立 `async fn`（core_fs / core_shell / core_net /
//!   core_memory），它们复用 `harness_tools` 的 `pub(crate)` 共享 helper（路径沙箱、
//!   权限门控、备份/diff、输出截断、联网/SSRF）。行为完全不变，零行为变更；既有
//!   harness/mcp 测试继续覆盖。
//! - `McpBridgePlugin` 仍桥接 `harness_tools::execute_mcp_tool`（MCP 工具按需经
//!   `McpRegistry` 调用，v1.2 未变动）。
//! - **Phase 4 B（动态外部插件）**：新增 `ExternalProcessPlugin`（统一前缀 `ext__<id>__`），
//!   经 `external_plugin::ExternalPluginRegistry` 的 JSON-RPC stdio 进程桥接入
//!   `~/.genhub/plugins/<id>/` 下的第三方插件（清单 + 签名校验 + 动态发现工具）。
//!   设计与 MCP 桥一致：按需重连、用完即关、工具定义注入 Agent 提示词。
//!
//! 对象安全说明：trait 的 `execute` 返回 `Pin<Box<dyn Future>>`（而非 `async fn`），
//! 以保证 `Box<dyn Plugin>` 可对象安全分发，且不引入 `async_trait` 新依赖。
//!
//! 原则：借鉴理念、自研实现、不破坏现有 A/B/C/P1-P4 + updater 功能、可灰度。

use crate::commands::capability::Capability;
use crate::db::Database;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;
use tauri::Window;

/// 工具目录：工具名 → (所属插件, 能力集合)。
#[derive(Default)]
pub struct ToolRegistry {
    tools: HashMap<String, ToolEntry>,
    /// 插件级能力（即便该插件无静态工具，如动态桥接的 mcp_bridge，也在此登记）。
    plugin_caps: HashMap<String, Vec<Capability>>,
}

pub struct ToolEntry {
    pub plugin: String,
    pub caps: Vec<Capability>,
}

impl ToolRegistry {
    pub fn insert(&mut self, plugin: &str, name: &str, caps: Vec<Capability>) {
        self.tools.insert(
            name.to_string(),
            ToolEntry {
                plugin: plugin.to_string(),
                caps,
            },
        );
    }

    /// 登记插件级能力（供能力汇总/审计；与工具注册解耦，动态插件亦可登记）。
    pub fn insert_plugin(&mut self, plugin: &str, caps: Vec<Capability>) {
        self.plugin_caps.insert(plugin.to_string(), caps);
    }

    pub fn contains(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    pub fn capabilities_of(&self, name: &str) -> Option<Vec<Capability>> {
        self.tools.get(name).map(|e| e.caps.clone())
    }

    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    /// 按插件聚合能力，供审计/能力 UI 使用（基于插件级能力，含动态桥接插件）。
    pub fn capability_summary(&self) -> Value {
        let mut by_plugin: HashMap<String, Vec<String>> = HashMap::new();
        for (p, caps) in &self.plugin_caps {
            let list = by_plugin.entry(p.clone()).or_default();
            for c in caps {
                let s = c.as_str().to_string();
                if !list.contains(&s) {
                    list.push(s);
                }
            }
        }
        serde_json::json!(by_plugin)
    }
}

/// 插件上下文（v1.1 暂为空；后续可注入 AppHandle / 全局配置）。
#[derive(Default)]
pub struct PluginContext;

/// 插件接口：工具即插件，统一生命周期 + 执行。
pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn capabilities(&self) -> Vec<Capability>;
    fn register_tools(&self, reg: &mut ToolRegistry);
    fn init(&self, _ctx: &PluginContext) -> Result<(), String> {
        Ok(())
    }
    fn shutdown(&self) {}
    /// v1.1：执行本插件名下工具，返回字符串结果。
    /// 返回 `Pin<Box<dyn Future>>` 以保持 trait 对象安全（无需 `async_trait` 依赖）。
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>>;
}

// ===== 内置插件（编译期） =====

pub struct CoreFsPlugin;
impl Plugin for CoreFsPlugin {
    fn name(&self) -> &str {
        "core_fs"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::FsRead, Capability::FsWrite]
    }
    fn register_tools(&self, reg: &mut ToolRegistry) {
        for (n, c) in [
            ("read_file", Capability::FsRead),
            ("list_dir", Capability::FsRead),
            ("grep_files", Capability::FsRead),
            ("find_files", Capability::FsRead),
            ("write_file", Capability::FsWrite),
            ("edit_file", Capability::FsWrite),
        ] {
            reg.insert("core_fs", n, vec![c]);
        }
    }
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            use crate::commands::plugins::core_fs;
            match name {
                "read_file" => core_fs::read_file(window, db, args).await,
                "write_file" => core_fs::write_file(window, db, args).await,
                "edit_file" => core_fs::edit_file(window, db, args).await,
                "list_dir" => core_fs::list_dir(window, db, args).await,
                "grep_files" => core_fs::grep_files(window, db, args).await,
                "find_files" => core_fs::find_files(window, db, args).await,
                _ => format!("未知工具: {}", name),
            }
        })
    }
}

pub struct CoreShellPlugin;
impl Plugin for CoreShellPlugin {
    fn name(&self) -> &str {
        "core_shell"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::ShellExec]
    }
    fn register_tools(&self, reg: &mut ToolRegistry) {
        reg.insert("core_shell", "run_command", vec![Capability::ShellExec]);
    }
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            use crate::commands::plugins::core_shell;
            match name {
                "run_command" => core_shell::run_command(window, db, args).await,
                _ => format!("未知工具: {}", name),
            }
        })
    }
}

pub struct CoreNetPlugin;
impl Plugin for CoreNetPlugin {
    fn name(&self) -> &str {
        "core_net"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::NetSearch, Capability::NetHttp]
    }
    fn register_tools(&self, reg: &mut ToolRegistry) {
        reg.insert("core_net", "web_search", vec![Capability::NetSearch]);
        reg.insert("core_net", "web_fetch", vec![Capability::NetHttp]);
    }
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            use crate::commands::plugins::core_net;
            match name {
                "web_search" => core_net::web_search(window, db, args).await,
                "web_fetch" => core_net::web_fetch(window, db, args).await,
                _ => format!("未知工具: {}", name),
            }
        })
    }
}

pub struct CoreMemoryPlugin;
impl Plugin for CoreMemoryPlugin {
    fn name(&self) -> &str {
        "core_memory"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::FsRead, Capability::FsWrite]
    }
    fn register_tools(&self, reg: &mut ToolRegistry) {
        reg.insert("core_memory", "memory_search", vec![Capability::FsRead]);
        reg.insert("core_memory", "memory_write", vec![Capability::FsWrite]);
    }
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            use crate::commands::plugins::core_memory;
            match name {
                "memory_search" => core_memory::memory_search(window, db, args).await,
                "memory_write" => core_memory::memory_write(window, db, args).await,
                _ => format!("未知工具: {}", name),
            }
        })
    }
}

pub struct McpBridgePlugin;
impl Plugin for McpBridgePlugin {
    fn name(&self) -> &str {
        "mcp_bridge"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::McpUse]
    }
    // MCP 工具在运行时由 McpRegistry 动态发现，v1.1 不静态注册；
    // 执行经 harness_tools::execute_mcp_tool 桥接（能力统一归为 McpUse）。
    fn register_tools(&self, _reg: &mut ToolRegistry) {}
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            crate::commands::harness_tools::execute_mcp_tool(window, db, name, args).await
        })
    }
}

/// Phase 4 B：动态外部插件桥（进程桥，类比 McpBridgePlugin）。
/// 工具名统一前缀 `ext__<id>__<tool>`，执行经 `ExternalPluginRegistry` 桥接；
/// 工具在运行时由插件进程 `list_tools` 动态发现，能力保守归为 `McpUse`（Ask）。
pub struct ExternalProcessPlugin;
impl Plugin for ExternalProcessPlugin {
    fn name(&self) -> &str {
        "external"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::McpUse]
    }
    fn register_tools(&self, _reg: &mut ToolRegistry) {}
    fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> Pin<Box<dyn Future<Output = String> + Send + 'a>> {
        Box::pin(async move {
            let parts: Vec<&str> = name.split("__").collect();
            if parts.len() < 3 || parts[0] != "ext" {
                return format!("非法的外部插件工具名: {}", name);
            }
            let plugin_id = parts[1].to_string();
            let tool = parts[2..].join("__");
            // 权限门控：与 MCP 桥接保持一致，统一走 capability seam
            //（硬拒绝 → 拦截；分类策略 auto → 放行；ask → 弹窗确认）。
            // 此前外部插件完全绕过门控，用户在「能力权限」面板的设置对它不起任何作用。
            let summary = format!("调用外部插件工具 {}（plugin: {}）", tool, plugin_id);
            if !crate::commands::harness_tools::check_permission(window, db, name, &summary, None)
                .await
            {
                return "用户拒绝了本次外部插件工具调用。".to_string();
            }
            match crate::commands::external_plugin::ext_registry()
                .call_tool(&plugin_id, &tool, args.clone())
                .await
            {
                Ok(s) => s,
                Err(e) => format!("外部插件工具调用失败: {}", e),
            }
        })
    }
}

/// 内置插件清单（编译期全量）。
fn builtin_plugins() -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(CoreFsPlugin),
        Box::new(CoreShellPlugin),
        Box::new(CoreNetPlugin),
        Box::new(CoreMemoryPlugin),
        Box::new(McpBridgePlugin),
        Box::new(ExternalProcessPlugin),
    ]
}

/// 构建内置插件注册表（工具目录；用于能力汇总/单测）。
pub fn build_builtin_registry() -> ToolRegistry {
    let mut reg = ToolRegistry::default();
    let ctx = PluginContext;
    for p in builtin_plugins() {
        reg.insert_plugin(p.name(), p.capabilities());
        let _ = p.init(&ctx);
        p.register_tools(&mut reg);
    }
    reg
}

/// 插件宿主：注册表 + 插件实例（进程内唯一单例）。
pub struct PluginHost {
    registry: ToolRegistry,
    plugins: Vec<Box<dyn Plugin>>,
}

impl PluginHost {
    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    /// 解析工具名归属的插件（mcp__* → mcp_bridge；ext__* → external）。
    pub fn plugin_for(&self, name: &str) -> Option<&str> {
        if let Some(e) = self.registry.tools.get(name) {
            return Some(&e.plugin);
        }
        if name.starts_with("mcp__") {
            return Some("mcp_bridge");
        }
        if name.starts_with("ext__") {
            return Some("external");
        }
        None
    }

    /// 统一分发：找到归属插件并调用其 handler。
    pub async fn execute<'a>(
        &'a self,
        name: &'a str,
        window: &'a Window,
        db: &'a Database,
        args: &'a Value,
    ) -> String {
        if let Some(pname) = self.plugin_for(name) {
            if let Some(p) = self.plugins.iter().find(|p| p.name() == pname) {
                return p.execute(name, window, db, args).await;
            }
        }
        format!("未知工具: {}", name)
    }
}

/// 构建插件宿主。
pub fn build_builtin_host() -> PluginHost {
    let mut reg = ToolRegistry::default();
    let plugins = builtin_plugins();
    let ctx = PluginContext;
    for p in &plugins {
        reg.insert_plugin(p.name(), p.capabilities());
        let _ = p.init(&ctx);
    }
    for p in &plugins {
        p.register_tools(&mut reg);
    }
    PluginHost { registry: reg, plugins }
}

/// 全局单例宿主（进程内唯一）。
pub fn builtin_host() -> &'static PluginHost {
    static H: OnceLock<PluginHost> = OnceLock::new();
    H.get_or_init(build_builtin_host)
}

/// 全局单例注册表（供能力汇总/单测，等价于宿主内的注册表）。
pub fn builtin_registry() -> &'static ToolRegistry {
    builtin_host().registry()
}

/// 统一分发入口（v1.1：**真正的**主分发，已被 chat.rs / subagent.rs 使用）。
/// 路由：注册表内置工具 → 对应插件 handler；`mcp__*` → mcp_bridge handler。
pub async fn execute_via_registry(
    name: &str,
    window: &Window,
    db: &Database,
    args: Value,
) -> String {
    builtin_host().execute(name, window, db, &args).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::capability::capability_for_tool;

    const BUILTINS: &[&str] = &[
        "read_file", "write_file", "edit_file", "list_dir", "grep_files", "run_command",
        "find_files", "web_search", "web_fetch", "memory_search", "memory_write",
    ];

    #[test]
    fn registry_covers_all_builtins() {
        let reg = build_builtin_registry();
        for n in BUILTINS {
            assert!(reg.contains(n), "注册表遗漏内置工具: {}", n);
        }
        assert_eq!(reg.names().len(), BUILTINS.len(), "注册表工具数应与内置一致");
    }

    #[test]
    fn registry_caps_match_tool_mapping() {
        let reg = build_builtin_registry();
        for n in [
            "read_file", "write_file", "run_command", "web_search", "web_fetch",
            "memory_search", "memory_write",
        ] {
            let reg_caps = reg.capabilities_of(n).expect("应有能力");
            let tool_cap = capability_for_tool(n).expect("capability_for_tool 应识别");
            assert!(
                reg_caps.contains(&tool_cap),
                "{} 能力不一致: 注册表 {:?} vs capability_for_tool {:?}",
                n,
                reg_caps,
                tool_cap
            );
        }
    }

    #[test]
    fn plugin_capability_summary_present() {
        let reg = build_builtin_registry();
        let s = reg.capability_summary();
        for p in ["core_fs", "core_shell", "core_net", "core_memory", "mcp_bridge"] {
            assert!(s.get(p).is_some(), "能力汇总缺少插件: {}", p);
        }
        let fs = s.get("core_fs").and_then(|v| v.as_array()).expect("core_fs 能力数组");
        let fs_strs: Vec<&str> = fs.iter().filter_map(|x| x.as_str()).collect();
        assert!(fs_strs.contains(&"fs.read"));
        assert!(fs_strs.contains(&"fs.write"));
    }

    #[test]
    fn host_routes_builtin_to_plugin() {
        let h = build_builtin_host();
        assert_eq!(h.plugin_for("read_file"), Some("core_fs"));
        assert_eq!(h.plugin_for("write_file"), Some("core_fs"));
        assert_eq!(h.plugin_for("run_command"), Some("core_shell"));
        assert_eq!(h.plugin_for("web_search"), Some("core_net"));
        assert_eq!(h.plugin_for("web_fetch"), Some("core_net"));
        assert_eq!(h.plugin_for("memory_search"), Some("core_memory"));
        assert_eq!(h.plugin_for("memory_write"), Some("core_memory"));
    }

    #[test]
    fn host_routes_mcp_and_ext_and_unknown() {
        let h = build_builtin_host();
        // P3：MCP 工具经 mcp_bridge 桥接
        assert_eq!(h.plugin_for("mcp__fs-test__list"), Some("mcp_bridge"));
        assert_eq!(h.plugin_for("mcp__anything"), Some("mcp_bridge"));
        // Phase 4 B：外部插件工具必须路由到 external 桥（否则会掉进「未知工具」被当成技能调用）
        assert_eq!(h.plugin_for("ext__demo__hello"), Some("external"));
        assert_eq!(h.plugin_for("ext__local-files__list_directory"), Some("external"));
        assert_eq!(h.plugin_for("not_a_real_tool"), None);
    }
}
