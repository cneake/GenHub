//! Phase 4：动态外部插件 —— 清单（manifest）结构、发现与签名校验。
//!
//! 设计来源：`docs/GENHUB_DSH_FUSION_DESIGN.md` §2.4。外部插件 = 经「进程桥」接入
//! GenHub 的第三方能力，`McpBridgePlugin` 之外的另一种插件源（设计书称 v2 外部动态插件）。
//!
//! 约定：
//! - 插件目录：`~/.genhub/plugins/<plugin_id>/`，内含 `plugin.json`（清单）与可选 `plugin.json.minisig`（minisign 签名）。
//! - 清单 `entry` 是启动命令（如 `python`），`args` 是参数（如 `["plugin.py"]`），进程以插件目录为 cwd 启动。
//! - 进程与 GenHub 用**换行分隔的 JSON-RPC 2.0**（stdout/stdin）通信：
//!   - `list_tools` → `{"tools":[{name,description,parameters}]}`
//!   - `call_tool` `{"name","args"}` → `{"content":"..."}`
//! - 签名校验复用 updater 的 minisign 公钥体系：有 `minisign` CLI + `.minisig` 时做真校验；
//!   否则（开发/未签名模式）降级为告警并返回 Ok（不阻断加载）。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// 单个工具声明（运行时由 list_tools 返回，也可在清单静态预填作为展示元数据）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDecl {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub parameters: Value,
}

/// 插件清单（plugin.json）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    /// 插件唯一 ID（工具名前缀 ext__<id>__）
    pub id: String,
    /// 展示名
    pub name: String,
    /// 版本
    pub version: String,
    /// 声明的能力（best-effort，仅供 UI；执行时统一按 McpUse 桥接，保守 Ask）
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// 启动命令（如 python / node / 某可执行文件）
    pub entry: String,
    /// 启动参数（如 ["plugin.py"]）
    #[serde(default)]
    pub args: Vec<String>,
    /// 静态预填的工具（可选；运行时以 list_tools 为准）
    #[serde(default)]
    pub tools: Vec<ToolDecl>,
}

impl PluginManifest {
    /// 从 plugin.json 路径加载并做基本字段校验。
    pub fn load(path: &Path) -> Result<Self, String> {
        let s = std::fs::read_to_string(path)
            .map_err(|e| format!("读取插件清单失败 {}: {}", path.display(), e))?;
        let m: PluginManifest = serde_json::from_str(&s)
            .map_err(|e| format!("插件清单 JSON 解析失败 {}: {}", path.display(), e))?;
        if m.id.is_empty() || m.name.is_empty() || m.entry.is_empty() {
            return Err(format!("插件清单字段不完整（需 id/name/entry）: {}", path.display()));
        }
        Ok(m)
    }

    /// 外部工具名前缀：`ext__<id>__`。
    pub fn tool_prefix(&self) -> String {
        format!("ext__{}__", self.id)
    }

    /// 拼接带前缀的完整工具名：`ext__<id>__<tool>`。
    pub fn full_tool_name(&self, tool: &str) -> String {
        format!("ext__{}__{}", self.id, tool)
    }

    /// 把静态声明的工具转成 OpenAI function 定义（带前缀）。
    pub fn tool_defs(&self) -> Vec<Value> {
        self.tools
            .iter()
            .map(|t| self.tool_def_from_decl(t))
            .collect()
    }

    pub fn tool_def_from_decl(&self, t: &ToolDecl) -> Value {
        let params = if t.parameters.get("type").is_some() {
            t.parameters.clone()
        } else {
            json!({ "type": "object", "properties": {}, "additionalProperties": true })
        };
        json!({
            "type": "function",
            "function": {
                "name": self.full_tool_name(&t.name),
                "description": format!("[插件·{}] {}", self.id, t.description),
                "parameters": params,
            }
        })
    }
}

/// 发现 base 下所有插件：base/<id>/plugin.json。
pub fn discover_plugins(base: &Path) -> Vec<(PluginManifest, PathBuf)> {
    let mut out = Vec::new();
    let read = match std::fs::read_dir(base) {
        Ok(r) => r,
        Err(_) => return out,
    };
    for ent in read.flatten() {
        let dir = ent.path();
        if !dir.is_dir() {
            continue;
        }
        let mp = dir.join("plugin.json");
        if !mp.exists() {
            continue;
        }
        match PluginManifest::load(&mp) {
            Ok(m) => out.push((m, mp)),
            Err(e) => log::warn!("[plugin] 跳过插件 {}: {}", dir.display(), e),
        }
    }
    out
}

/// 外部插件基目录：`~/.genhub/plugins/`。
pub fn plugins_base_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".genhub").join("plugins")
}

/// 读取 updater 公钥（用于插件签名校验复用同一密钥体系）。
/// 返回公钥内容字符串；找不到则返回空串（校验将降级为告警）。
pub fn read_updater_pubkey() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    // 1) 构建期：仓库内 .tauri 公钥
    candidates.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.tauri/genhub-updater.key.pub"
    )));
    // 2) 运行期：从可执行文件所在目录/上层查找（发布包不含写死开发路径）
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(".tauri").join("genhub-updater.key.pub"));
            candidates.push(dir.join("genhub-updater.key.pub"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join(".tauri").join("genhub-updater.key.pub"));
            }
        }
    }
    for c in candidates {
        if let Ok(s) = std::fs::read_to_string(&c) {
            return s.trim().to_string();
        }
    }
    String::new()
}

/// 校验插件清单签名（复用 updater 的 minisign 公钥体系）。
/// 有 `minisign` CLI 且存在 `.minisig` 时做真校验；否则降级为告警并返回 Ok。
pub fn verify_signature(manifest_path: &Path, pubkey: &str) -> Result<(), String> {
    let sig = manifest_path.with_extension("json.minisig"); // plugin.json.minisig
    if !sig.exists() {
        log::warn!(
            "[plugin] {} 未提供 .minisig 签名，跳过校验（开发/未签名模式）",
            manifest_path.display()
        );
        return Ok(());
    }
    if pubkey.is_empty() {
        log::warn!("[plugin] 未找到 updater 公钥，跳过签名校验（开发模式）");
        return Ok(());
    }
    let ok = std::process::Command::new("minisign")
        .arg("verify")
        .arg("-P")
        .arg(pubkey)
        .arg("-m")
        .arg(manifest_path)
        .arg("-s")
        .arg(&sig)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(format!("插件 {} minisign 校验失败", manifest_path.display()))
    }
}
