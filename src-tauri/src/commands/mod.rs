// GenHub Tauri Commands - 按功能模块拆分
// 原 lib.rs 2958 行 → 拆分为 8 个子模块

pub mod agent_chat;
pub mod settings;
pub mod tools;
pub mod provider;
pub mod mcp_cmd;
pub mod capability;
pub mod plugin;
pub mod plugin_manifest;
pub mod external_plugin;
pub mod plugins;
pub mod chat;
pub mod event_log;
pub mod harness_tools;
pub mod memory;
pub mod trace;
pub mod embed;
pub mod subagent;
pub mod misc;
