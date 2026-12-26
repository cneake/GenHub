//! Phase 3 v1.2：内置工具实现体物理搬入各自插件模块。
//!
//! v1.1 时各插件 handler 仅包裹 `harness_tools::execute_builtin_tool`（一个大 match）；
//! v1.2 把 11 个内置工具的执行体分别落地到 `core_fs` / `core_shell` / `core_net` /
//! `core_memory` 模块，每个工具是独立的 `async fn`，直接调用 `harness_tools` 的
//! `pub(crate)` 共享 helper（路径沙箱、权限门控、备份/diff、输出截断、联网/SSRF 等）。
//! 行为完全不变，仅做物理归位，零行为变更；既有 harness/mcp 单测继续覆盖。

pub mod core_fs;
pub mod core_shell;
pub mod core_net;
pub mod core_memory;
