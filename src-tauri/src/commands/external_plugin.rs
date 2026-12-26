//! Phase 4：动态外部插件 —— 注册表 + 进程桥（JSON-RPC over stdio）。
//!
//! 进程桥协议（换行分隔 JSON-RPC 2.0，stdout/stdin）：
//! - `list_tools` `{}` → `{"tools":[{name,description,parameters}]}`
//! - `call_tool` `{"name","args"}` → `{"content":"..."}`
//! 复用 `plugin_manifest` 的清单/发现/签名校验；工具名统一前缀 `ext__<id>__`。

use crate::commands::plugin_manifest::{
    discover_plugins, plugins_base_dir, read_updater_pubkey, verify_signature, PluginManifest,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command as TokioCommand};
use tokio::sync::Mutex;

/// 外部插件注册表（进程内单例）：缓存清单、工具定义与运行时错误。
pub struct ExternalPluginRegistry {
    /// plugin_id -> 清单
    manifests: Mutex<HashMap<String, PluginManifest>>,
    /// plugin_id -> 清单所在目录（用于 cwd）
    dirs: Mutex<HashMap<String, PathBuf>>,
    /// plugin_id -> 缓存的工具定义（OpenAI function 格式，前缀 ext__<id>__）
    tool_defs: Mutex<HashMap<String, Vec<Value>>>,
    /// plugin_id -> 最近错误（前端展示）
    last_error: Mutex<HashMap<String, String>>,
    /// plugin_id -> (清单, 错误信息)：签名校验失败被拒的插件（仅展示，未加载）
    sig_failed: Mutex<HashMap<String, (PluginManifest, String)>>,
}

impl Default for ExternalPluginRegistry {
    fn default() -> Self {
        Self {
            manifests: Mutex::new(HashMap::new()),
            dirs: Mutex::new(HashMap::new()),
            tool_defs: Mutex::new(HashMap::new()),
            last_error: Mutex::new(HashMap::new()),
            sig_failed: Mutex::new(HashMap::new()),
        }
    }
}

impl ExternalPluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 发现 base 下插件并加载（含签名校验）；覆盖式刷新。
    pub async fn discover_and_load(&self) {
        let base = plugins_base_dir();
        self.discover_and_load_in(&base).await;
    }

    /// 发现指定 base 下插件并加载（含签名校验）；覆盖式刷新。供测试注入临时目录。
    pub async fn discover_and_load_in(&self, base: &Path) {
        let found = discover_plugins(base);
        let pubkey = read_updater_pubkey();
        let mut manifests = self.manifests.lock().await;
        let mut dirs = self.dirs.lock().await;
        let mut sig_failed = self.sig_failed.lock().await;
        manifests.clear();
        dirs.clear();
        sig_failed.clear();
        for (m, path) in found {
            let dir = path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| base.to_path_buf());
            if let Err(e) = verify_signature(&path, &pubkey) {
                log::warn!("[plugin] 签名校验失败，跳过插件 {}: {}", m.id, e);
                sig_failed.insert(m.id.clone(), (m, e));
                continue;
            }
            let id = m.id.clone();
            manifests.insert(id.clone(), m);
            dirs.insert(id, dir);
        }
    }

    /// 连接每个插件进程，拉取工具定义并缓存（按需重连、用完即关，类比 McpRegistry）。
    pub async fn refresh(&self) {
        self.discover_and_load().await;
        self.load_tool_defs().await;
    }

    /// 指定 base 刷新（测试用，注入临时插件目录）。
    pub async fn refresh_in(&self, base: &Path) {
        self.discover_and_load_in(base).await;
        self.load_tool_defs().await;
    }

    /// 连接每个已发现插件进程，拉取工具定义并缓存（覆盖式）。
    async fn load_tool_defs(&self) {
        // 覆盖式刷新：清掉上一轮的缓存状态（签名失败项由 discover_and_load 重建）
        self.tool_defs.lock().await.clear();
        self.last_error.lock().await.clear();
        let snapshot: Vec<(String, PluginManifest, PathBuf)> = {
            let manifests = self.manifests.lock().await;
            let dirs = self.dirs.lock().await;
            manifests
                .iter()
                .map(|(id, m)| {
                    let d = dirs.get(id).cloned().unwrap_or_else(|| plugins_base_dir().join(id));
                    (id.clone(), m.clone(), d)
                })
                .collect()
        };
        for (id, m, dir) in snapshot {
            match list_tools(&m, &dir).await {
                Ok(defs) => {
                    let n = defs.len();
                    self.tool_defs.lock().await.insert(id.clone(), defs);
                    self.last_error.lock().await.remove(&id);
                    log::info!("[plugin] 外部插件 '{}' 接入成功，工具数 {}", id, n);
                }
                Err(e) => {
                    self.last_error.lock().await.insert(id.clone(), e.clone());
                    log::warn!("[plugin] 外部插件 '{}' list_tools 失败: {}", id, e);
                }
            }
        }
    }

    /// 当前已缓存的外部插件工具定义（合并所有插件，前缀 ext__<id>__）。
    pub async fn cached_tool_defs(&self) -> Vec<Value> {
        let g = self.tool_defs.lock().await;
        let mut all = Vec::new();
        for v in g.values() {
            all.extend(v.iter().cloned());
        }
        all
    }

    /// 调用一个外部插件工具：`ext__<id>__<tool>` 拆出 id/tool 后桥接进程执行。
    pub async fn call_tool(
        &self,
        plugin_id: &str,
        tool: &str,
        args: Value,
    ) -> Result<String, String> {
        let (m, dir) = {
            let manifests = self.manifests.lock().await;
            let dirs = self.dirs.lock().await;
            let m = manifests
                .get(plugin_id)
                .cloned()
                .ok_or_else(|| format!("找不到外部插件 '{}'", plugin_id))?;
            let d = dirs
                .get(plugin_id)
                .cloned()
                .unwrap_or_else(|| plugins_base_dir().join(plugin_id));
            (m, d)
        };
        call_tool(&m, &dir, tool, args).await
    }

    /// 完整状态（前端展示）：清单元数据 + 接入状态 + 签名校验结果 + 工具清单。
    pub async fn full_status(&self) -> Vec<Value> {
        let manifests = self.manifests.lock().await;
        let sig_failed = self.sig_failed.lock().await;
        let defs = self.tool_defs.lock().await;
        let errs = self.last_error.lock().await;
        let mut ids: Vec<String> = manifests.keys().cloned().collect();
        ids.extend(sig_failed.keys().cloned());
        ids.sort();
        ids.dedup();
        let mut out = Vec::new();
        for id in ids {
            let (name, version, capabilities, entry) = if let Some(m) = manifests.get(&id) {
                (
                    m.name.clone(),
                    m.version.clone(),
                    m.capabilities.clone(),
                    m.entry.clone(),
                )
            } else if let Some((m, _)) = sig_failed.get(&id) {
                (
                    m.name.clone(),
                    m.version.clone(),
                    m.capabilities.clone(),
                    m.entry.clone(),
                )
            } else {
                continue;
            };
            let is_sig_failed = sig_failed.contains_key(&id);
            let tool_names: Vec<String> = defs
                .get(&id)
                .map(|v| {
                    v.iter()
                        .filter_map(|t| {
                            t["function"]["name"]
                                .as_str()
                                .map(|s| s.to_string())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let connected = defs.contains_key(&id);
            out.push(json!({
                "plugin_id": id,
                "name": name,
                "version": version,
                "capabilities": capabilities,
                "entry": entry,
                "connected": connected,
                "tool_count": tool_names.len(),
                "tools": tool_names,
                "signature_verified": !is_sig_failed,
                "error": if is_sig_failed {
                    sig_failed.get(&id).map(|(_, e)| e.clone())
                } else {
                    errs.get(&id).cloned()
                },
            }));
        }
        out
    }
}

/// Tauri 命令：列出 `~/.genhub/plugins/` 下已发现的外部插件（含签名/接入状态）。
#[tauri::command]
pub async fn list_external_plugins() -> Result<Vec<Value>, String> {
    Ok(ext_registry().full_status().await)
}

/// Tauri 命令：重新发现并刷新外部插件（发现 + 拉取工具定义），返回最新状态。
#[tauri::command]
pub async fn refresh_external_plugins() -> Result<Vec<Value>, String> {
    ext_registry().refresh().await;
    Ok(ext_registry().full_status().await)
}

/// 全局单例注册表。
pub fn ext_registry() -> &'static ExternalPluginRegistry {
    static R: OnceLock<ExternalPluginRegistry> = OnceLock::new();
    R.get_or_init(ExternalPluginRegistry::new)
}

/// 构建插件启动命令：脚本类（python/npx/...）在 Windows 经 cmd /c 包装，隐藏黑窗口。
fn build_command(entry: &str, args: &[String], dir: &std::path::Path) -> TokioCommand {
    #[cfg(windows)]
    let is_script = matches!(
        entry,
        "npx" | "npm" | "pnpm" | "yarn" | "bun" | "bunx" | "deno" | "python" | "python3"
    ) || entry.ends_with(".cmd")
        || entry.ends_with(".bat");
    let mut cmd = if cfg!(windows) && is_script {
        let mut c = TokioCommand::new("cmd");
        c.arg("/c").arg(entry);
        c
    } else {
        TokioCommand::new(entry)
    };
    cmd.args(args);
    cmd.current_dir(dir);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    cmd
}

/// 一次性 JSON-RPC 请求/响应：启动进程 → 写请求 → 读一行响应 → 关闭进程。
async fn rpc_once(
    m: &PluginManifest,
    dir: &std::path::Path,
    method: &str,
    params: Value,
) -> Result<Value, String> {
    let mut child: Child = build_command(&m.entry, &m.args, dir)
        .spawn()
        .map_err(|e| format!("插件进程启动失败 ({}): {}", m.id, e))?;
    let mut stdin = child.stdin.take().ok_or_else(|| format!("插件 {} 无 stdin", m.id))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("插件 {} 无 stdout", m.id))?;
    let mut reader = BufReader::new(stdout);

    let req = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    line.push('\n');
    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(|e| format!("写请求失败: {}", e))?;
    stdin.flush().await.map_err(|e| format!("flush 失败: {}", e))?;

    let mut resp = String::new();
    match tokio::time::timeout(Duration::from_secs(30), reader.read_line(&mut resp)).await {
        Ok(Ok(n)) if n > 0 => {}
        Ok(Ok(_)) => {
            let _ = child.kill().await;
            return Err(format!("插件 {} 无响应(EOF)", m.id));
        }
        Ok(Err(e)) => {
            let _ = child.kill().await;
            return Err(format!("读取响应失败: {}", e));
        }
        Err(_) => {
            let _ = child.kill().await;
            return Err(format!("插件 {} 响应超时(30s)", m.id));
        }
    }
    let _ = child.kill().await;

    let v: Value = serde_json::from_str(resp.trim())
        .map_err(|e| format!("插件 {} 响应非 JSON: {}", m.id, e))?;
    if let Some(err) = v.get("error") {
        return Err(format!("插件 {} 返回错误: {}", m.id, err));
    }
    v.get("result")
        .cloned()
        .ok_or_else(|| format!("插件 {} 响应缺少 result", m.id))
}

/// list_tools：拉取插件暴露的工具并转成带前缀的 function 定义。
async fn list_tools(m: &PluginManifest, dir: &std::path::Path) -> Result<Vec<Value>, String> {
    let r = rpc_once(m, dir, "list_tools", json!({})).await?;
    let tools = r
        .get("tools")
        .and_then(|t| t.as_array())
        .ok_or_else(|| format!("插件 {} list_tools 响应缺少 tools", m.id))?;
    let prefix = format!("ext__{}__", m.id);
    let mut defs = Vec::new();
    for t in tools {
        let name = t
            .get("name")
            .and_then(|x| x.as_str())
            .ok_or_else(|| format!("插件 {} 工具缺 name", m.id))?;
        let desc = t.get("description").and_then(|x| x.as_str()).unwrap_or(name);
        let params = t
            .get("parameters")
            .cloned()
            .unwrap_or(json!({ "type": "object", "properties": {}, "additionalProperties": true }));
        defs.push(json!({
            "type": "function",
            "function": {
                "name": format!("{}{}", prefix, name),
                "description": format!("[插件·{}] {}", m.id, desc),
                "parameters": params,
            }
        }));
    }
    Ok(defs)
}

/// call_tool：调用插件某个工具，返回文本内容。
async fn call_tool(
    m: &PluginManifest,
    dir: &std::path::Path,
    tool: &str,
    args: Value,
) -> Result<String, String> {
    let r = rpc_once(m, dir, "call_tool", json!({ "name": tool, "args": args })).await?;
    let content = r
        .get("content")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 在当前 temp 目录写一个最小 JSON-RPC stdio 插件（python），返回插件目录。
    fn write_demo_plugin(tag: &str) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!(
            "genhub-extplug-{}-{}",
            std::process::id(),
            tag
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // 自包含 python：读一行 JSON-RPC，list_tools / call_tool 二选一
        let py = r#"
import sys, json
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    req = json.loads(line)
    method = req.get("method")
    params = req.get("params", {})
    if method == "list_tools":
        result = {"tools": [{"name": "demo_hello", "description": "返回问候", "parameters": {"type": "object", "properties": {"name": {"type": "string"}}}}]}
    elif method == "call_tool":
        name = params.get("name")
        if name == "demo_hello":
            who = params.get("args", {}).get("name", "world")
            result = {"content": f"hello {who} from external plugin"}
        else:
            result = {"content": f"unknown tool {name}"}
    else:
        result = {"error": f"unknown method {method}"}
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": req.get("id", 1), "result": result}) + "\n")
    sys.stdout.flush()
"#;
        let py_path = dir.join("plugin.py");
        let mut f = std::fs::File::create(&py_path).unwrap();
        f.write_all(py.as_bytes()).unwrap();
        drop(f);
        let manifest = json!({
            "id": "demo",
            "name": "示例插件",
            "version": "0.0.1",
            "entry": "python",
            "args": [py_path.to_string_lossy().replace('\\', "/")],
            "tools": [{"name": "demo_hello", "description": "返回问候", "parameters": {}}]
        });
        let mut fm = std::fs::File::create(dir.join("plugin.json")).unwrap();
        fm.write_all(manifest.to_string().as_bytes()).unwrap();
        drop(fm);
        (dir, "python".to_string())
    }

    /// 集成测试（依赖 python；缺失则跳过，类比 hermes 测试）：
    /// 发现插件 → list_tools 注入 → call_tool 真实调用。
    #[tokio::test]
    async fn external_plugin_full_chain() {
        // 定位 python：优先 PATH，其次受管 python
        let py = if which::which("python").is_ok() {
            "python"
        } else if which::which("python3").is_ok() {
            "python3"
        } else {
            "C:/Users/Administrator/.workbuddy/binaries/python/versions/3.13.12/python.exe"
        };
        // 覆盖 manifest 的 entry 为定位到的 python
        let (dir, _entry) = write_demo_plugin("chain");
        // 用临时 env 把 plugins base 指向 dir 的父级需要改 discover；这里直接构造 manifest 调用桥。
        let manifest_path = dir.join("plugin.json");
        let m = PluginManifest::load(&manifest_path).unwrap();
        let mut m2 = m;
        m2.entry = py.to_string();

        // list_tools 桥
        let defs = list_tools(&m2, &dir).await.expect("list_tools 失败");
        assert!(!defs.is_empty(), "未发现外部插件工具");
        let name = defs[0]["function"]["name"].as_str().unwrap();
        assert_eq!(name, "ext__demo__demo_hello", "工具名前缀错误: {}", name);

        // call_tool 桥
        let out = call_tool(&m2, &dir, "demo_hello", json!({"name": "genhub"}))
            .await
            .expect("call_tool 失败");
        assert!(
            out.contains("hello genhub from external plugin"),
            "调用结果不符: {}",
            out
        );
        eprintln!("[test] 外部插件全链路通过 ✅");
    }

    /// 注册表级端到端（UI 实际调用路径）：写真实 demo 插件到临时 base/demo/，
    /// 经 `discover_and_load_in` → `load_tool_defs` → `full_status` → `call_tool` 验证整条链路。
    /// 区别于 external_plugin_full_chain（只测 list_tools/call_tool 自由函数）。
    #[tokio::test]
    async fn external_plugin_registry_full_chain() {
        let py = if which::which("python").is_ok() {
            "python"
        } else if which::which("python3").is_ok() {
            "python3"
        } else {
            "C:/Users/Administrator/.workbuddy/binaries/python/versions/3.13.12/python.exe"
        };
        let base = std::env::temp_dir().join(format!(
            "genhub-extbase-{}-{}",
            std::process::id(),
            "registry"
        ));
        let dir = base.join("demo");
        std::fs::create_dir_all(&dir).unwrap();
        let py_src = r#"
import sys, json
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    req = json.loads(line)
    method = req.get("method"); params = req.get("params", {}) or {}
    if method == "list_tools":
        result = {"tools":[{"name":"demo_hello","description":"问候","parameters":{"type":"object","properties":{"name":{"type":"string"}}}}]}
    elif method == "call_tool":
        name = params.get("name"); args = params.get("args", {})
        result = {"content": f"hello {args.get('name','world')} from external plugin"} if name == "demo_hello" else {"content": f"unknown {name}"}
    else:
        result = {"error": f"unknown {method}"}
    sys.stdout.write(json.dumps({"jsonrpc":"2.0","id":req.get("id",1),"result":result}) + "\n"); sys.stdout.flush()
"#;
        std::fs::write(dir.join("plugin.py"), py_src).unwrap();
        let manifest = json!({
            "id": "demo", "name": "示例插件", "version": "0.0.1",
            "entry": py, "args": [dir.join("plugin.py").to_string_lossy().replace('\\', "/")],
            "tools": [{"name": "demo_hello", "description": "问候"}]
        });
        std::fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();

        let reg = ExternalPluginRegistry::new();
        reg.refresh_in(&base).await;

        // 1) cached_tool_defs 含前缀工具
        let defs = reg.cached_tool_defs().await;
        assert!(!defs.is_empty(), "注册表未注入外部插件工具");
        let names: Vec<&str> = defs.iter().filter_map(|d| d["function"]["name"].as_str()).collect();
        assert!(
            names.iter().any(|n| *n == "ext__demo__demo_hello"),
            "工具名前缀错误: {:?}",
            names
        );

        // 2) full_status：已连接 + 工具数 + 未签名降级为已验签
        let status = reg.full_status().await;
        let demo = status
            .iter()
            .find(|s| s["plugin_id"].as_str() == Some("demo"))
            .expect("未发现 demo 插件");
        assert_eq!(demo["connected"].as_bool(), Some(true), "demo 未连接: {:?}", demo);
        assert!(
            demo["tool_count"].as_i64().unwrap_or(0) >= 1,
            "工具数为 0: {:?}",
            demo
        );
        assert_eq!(demo["signature_verified"].as_bool(), Some(true));

        // 3) call_tool 真实调用
        let out = reg
            .call_tool("demo", "demo_hello", json!({"name": "genhub"}))
            .await
            .expect("call_tool 失败");
        assert!(
            out.contains("hello genhub from external plugin"),
            "调用结果不符: {}",
            out
        );

        eprintln!("[test] 外部插件注册表全链路通过 ✅");
    }

    /// 单元测试：清单解析 + 工具名前缀 + 缺失字段报错。
    #[test]
    fn manifest_parse_and_prefix() {
        let tmp = std::env::temp_dir().join(format!("genhub-extplug-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let p = tmp.join("plugin.json");
        std::fs::write(
            &p,
            json!({"id":"x","name":"X","version":"1.0","entry":"node","args":["s.js"],"tools":[{"name":"t1","description":"d"}]}).to_string(),
        )
        .unwrap();
        let m = PluginManifest::load(&p).unwrap();
        assert_eq!(m.full_tool_name("t1"), "ext__x__t1");
        let defs = m.tool_defs();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0]["function"]["name"], "ext__x__t1");

        // 缺字段应报错
        let bad = tmp.join("bad.json");
        std::fs::write(&bad, json!({"id":"y","name":"Y"}).to_string()).unwrap();
        assert!(PluginManifest::load(&bad).is_err());
    }
}
