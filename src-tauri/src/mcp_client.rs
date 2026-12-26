//! P3: 把用户配置的 MCP server 暴露的工具接入 GenHub 自己的 harness 执行链。
//!
//! 设计要点：
//! - 不再只是"把配置写进外部 CLI"（mcp.rs 的 write_mcp_config_for_tool），而是 GenHub 的
//!   Agent 能直接调用这些 MCP 工具。
//! - 使用 rmcp 0.16 作为 MCP client。`().serve(transport).await` 拿到 client，
//!   `list_all_tools()` 取工具定义，`call_tool()` 执行。
//! - 为避免长期持有 `Client<T>` 泛型类型引发的不统一问题：server 连接采用**按需重连、用完即关**，
//!   仅把工具定义（serde_json::Value，无 rmcp 类型）缓存在进程内。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::State;
use tokio::sync::Mutex;
use rmcp::service::ServiceExt;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
// 注：TokioChildProcessBuilder::new 是私有的（rmcp 0.16 child_process.rs:162），
// 公开入口是 TokioChildProcess::builder(cmd)（同文件 96 行）。

use crate::db::Database;
use crate::mcp::McpServer;

/// McpRegistry 在 Tauri 中以 managed state 形式存在。
/// 只缓存工具定义（OpenAI function-calling 格式），不含 rmcp client 句柄。
pub struct McpRegistry {
    /// server_id -> 该 server 暴露的工具（已转成 OpenAI function 定义）
    tool_defs: Arc<Mutex<HashMap<String, Vec<Value>>>>,
    /// server_id -> 最近一次连接错误信息（用于前端展示）
    last_error: Arc<Mutex<HashMap<String, String>>>,
}

impl Default for McpRegistry {
    fn default() -> Self {
        Self {
            tool_defs: Arc::new(Mutex::new(HashMap::new())),
            last_error: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// 单个 MCP server 的连接超时（含 npx 拉包、进程启动、initialize 握手、list_tools）。
/// refresh 为并发执行，每个 server 独立计时；超时仅记 last_error，不影响其它 server。
const MCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// 连接单个 server → 拉工具清单 → 缓存定义；任何失败仅记 last_error，绝不 panic。
///
/// 抽成自由函数（而非 &self 方法）是为了在 `refresh` 里 `tokio::spawn`：
/// 只需 clone 两个 `Arc<Mutex<..>>` 即可安全并发，无需搬运 `&self` 的生命周期。
async fn connect_one(
    server: &McpServer,
    tool_defs: &Arc<Mutex<HashMap<String, Vec<Value>>>>,
    last_error: &Arc<Mutex<HashMap<String, String>>>,
) {
    // 记错并提前返回（保持与旧实现一致的错误语义）
    macro_rules! fail {
        ($($arg:tt)*) => {{
            let msg = format!($($arg)*);
            log::warn!("[mcp] server '{}': {}", server.id, msg);
            last_error.lock().await.insert(server.id.clone(), msg);
            return;
        }};
    }

    let client = match server.transport.as_str() {
        "stdio" => {
            let transport = match build_stdio(server).await {
                Ok(t) => t,
                Err(e) => fail!("transport 构建失败: {}", e),
            };
            match ().serve(transport).await {
                Ok(c) => c,
                Err(e) => fail!("初始化失败: {}", e),
            }
        }
        "http" | "streamable-http" => {
            let url = match server.url.clone() {
                Some(u) => u,
                None => fail!("缺少 url"),
            };
            match ().serve(StreamableHttpClientTransport::from_uri(url)).await {
                Ok(c) => c,
                Err(e) => fail!("初始化失败: {}", e),
            }
        }
        "sse" => fail!("rmcp 0.16 已移除 SSE 传输支持，请将该 MCP 服务器类型改为 streamable-http"),
        other => fail!("不支持的 MCP transport 类型: {}", other),
    };

    match client.list_all_tools().await {
        Ok(list) => {
            let defs: Vec<Value> = list.iter().map(|t| build_def(&server.id, t)).collect();
            let n = defs.len();
            tool_defs.lock().await.insert(server.id.clone(), defs);
            last_error.lock().await.remove(&server.id);
            log::info!("[mcp] server '{}' 接入成功，工具数 {}", server.id, n);
        }
        Err(e) => fail!("list_tools 失败: {}", e),
    }
    let _ = client.cancel().await;
}

impl McpRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 连接所有 enabled 的 MCP server，拉取工具定义并缓存。
    /// 已是幂等的：已缓存的 server 会跳过；失败仅记日志不 panic。
    ///
    /// **并发 + 单 server 超时**：各 server 在独立 task 中连接，互不影响；
    /// 单个 server 超时只记 last_error，不会拖垮整批刷新。
    /// 背景（实测）：用户库中若有失效包名（npm 404）或缺 API key 的 server，
    /// 原先的「串行 + 无超时」会让一次「刷新工具」卡住数分钟（12 个 server > 120s）。
    pub async fn refresh(&self, db: &Database) {
        let servers = match db.get_mcp_servers() {
            Ok(s) => s,
            Err(e) => {
                log::warn!("[mcp] 读取 MCP 配置失败: {}", e);
                return;
            }
        };
        // 只挑出「已启用且尚未缓存」的 server，避免无谓并发与重连
        let mut pending: Vec<McpServer> = Vec::new();
        {
            let cached = self.tool_defs.lock().await;
            for s in servers {
                if s.enabled && !cached.contains_key(&s.id) {
                    pending.push(s);
                }
            }
        }
        if pending.is_empty() {
            return;
        }
        log::info!(
            "[mcp] 并发刷新 {} 个 server（单 server 超时 {:?}）",
            pending.len(),
            MCP_CONNECT_TIMEOUT
        );

        let mut handles = Vec::with_capacity(pending.len());
        for server in pending {
            let tool_defs = self.tool_defs.clone();
            let last_error = self.last_error.clone();
            handles.push(tokio::spawn(async move {
                if tokio::time::timeout(
                    MCP_CONNECT_TIMEOUT,
                    connect_one(&server, &tool_defs, &last_error),
                )
                .await
                .is_err()
                {
                    let msg = format!("连接超时（{:?} 内未响应）", MCP_CONNECT_TIMEOUT);
                    log::warn!("[mcp] server '{}': {}", server.id, msg);
                    last_error.lock().await.insert(server.id.clone(), msg);
                }
            }));
        }
        for h in handles {
            let _ = h.await;
        }
    }

    /// 返回当前已缓存的全部 MCP 工具定义（合并所有 server）。
    pub async fn cached_tool_defs(&self) -> Vec<Value> {
        let g = self.tool_defs.lock().await;
        let mut all = Vec::new();
        for v in g.values() {
            all.extend(v.iter().cloned());
        }
        all
    }

    /// 返回各 server 接入状态摘要（给前端展示）。
    pub async fn status(&self) -> Vec<Value> {
        let defs = self.tool_defs.lock().await;
        let errs = self.last_error.lock().await;
        let mut out = Vec::new();
        let ids: std::collections::HashSet<String> =
            defs.keys().chain(errs.keys()).cloned().collect();
        for id in ids {
            let tool_count = defs.get(&id).map(|v| v.len()).unwrap_or(0);
            let error = errs.get(&id).cloned();
            out.push(json!({
                "server_id": id,
                "connected": defs.contains_key(&id),
                "tool_count": tool_count,
                "error": error,
            }));
        }
        out
    }

    /// 执行一个 MCP 工具调用。工具名格式：`mcp__<server_id>__<tool_name>`。
    /// 按需重连 server，执行后关闭连接。返回文本结果或错误信息。
    pub async fn call_tool(
        &self,
        db: &Database,
        full_name: &str,
        args: Value,
    ) -> Result<String, String> {
        let parts: Vec<&str> = full_name.split("__").collect();
        if parts.len() < 3 || parts[0] != "mcp" {
            return Err(format!("非法的 MCP 工具名: {}", full_name));
        }
        let server_id = parts[1].to_string();
        let tool_name = parts[2..].join("__");

        let server = db
            .get_mcp_server(&server_id)?
            .ok_or_else(|| format!("找不到 MCP server '{}'", server_id))?;
        if !server.enabled {
            return Err(format!("MCP server '{}' 未启用", server_id));
        }

        let result = match server.transport.as_str() {
            "stdio" => {
                let transport = build_stdio(&server).await?;
                let client = ().serve(transport).await.map_err(|e| format!("MCP 连接失败: {}", e))?;
                let params = rmcp::model::CallToolRequestParams {
                    meta: None,
                    name: tool_name.clone().into(),
                    arguments: args.as_object().cloned(),
                    task: None,
                };
                match tokio::time::timeout(Duration::from_secs(90), client.call_tool(params)).await {
                    Ok(Ok(r)) => { let _ = client.cancel().await; r }
                    Ok(Err(e)) => { let _ = client.cancel().await; return Err(format!("MCP 工具 '{}' 调用失败: {}", tool_name, e)); }
                    Err(_) => { let _ = client.cancel().await; return Err(format!("MCP 工具 '{}' 调用超时(90s)", tool_name)); }
                }
            }
            "http" | "streamable-http" => {
                let url = server.url.clone().ok_or_else(|| format!("MCP server '{}' 缺少 url", server.id))?;
                let transport = StreamableHttpClientTransport::from_uri(url);
                let client = ().serve(transport).await.map_err(|e| format!("MCP 连接失败: {}", e))?;
                let params = rmcp::model::CallToolRequestParams {
                    meta: None,
                    name: tool_name.clone().into(),
                    arguments: args.as_object().cloned(),
                    task: None,
                };
                match tokio::time::timeout(Duration::from_secs(90), client.call_tool(params)).await {
                    Ok(Ok(r)) => { let _ = client.cancel().await; r }
                    Ok(Err(e)) => { let _ = client.cancel().await; return Err(format!("MCP 工具 '{}' 调用失败: {}", tool_name, e)); }
                    Err(_) => { let _ = client.cancel().await; return Err(format!("MCP 工具 '{}' 调用超时(90s)", tool_name)); }
                }
            }
            "sse" => return Err("rmcp 0.16 已移除 SSE 支持，请将该 server 类型改为 streamable-http".to_string()),
            other => return Err(format!("不支持的 MCP transport 类型: {}", other)),
        };

        let text = extract_content(&result);
        if result.is_error == Some(true) {
            return Err(format!("MCP 工具 '{}' 返回错误:
{}", tool_name, text));
        }
        Ok(text)
    }
}

// ===== 传输构建 =====

/// 展开字符串里的 `%VAR%`（Windows 风格）环境变量引用。
/// 未定义的变量原样保留，便于用户在错误信息里看出是哪个变量没配。
///
/// 背景：内置 filesystem 预设的 args 是 `%USERPROFILE%`，此前未经展开直接传给 npx，
/// MCP server 会把它当成一个不存在的目录（连接失败或目录为空）。
fn expand_env_vars(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(len) => {
                let name = &after[..len];
                match std::env::var(name) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[len + 1..];
            }
            // 落单的 %，原样保留剩余部分
            None => {
                out.push('%');
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

async fn build_stdio(server: &McpServer) -> Result<TokioChildProcess, String> {
    let cmd = server
        .command
        .clone()
        .ok_or_else(|| format!("MCP server '{}' 缺少 command", server.id))?;
    let (program, mut args) = split_cmd(&cmd);
    if let Some(args_str) = &server.args {
        if let Ok(arr) = serde_json::from_str::<Vec<String>>(args_str) {
            // 展开 %USERPROFILE% 等环境变量：内置 filesystem 预设就依赖它，
            // 不展开会把字面量 "%USERPROFILE%" 当作路径传给 MCP server。
            args.extend(arr.iter().map(|a| expand_env_vars(a)));
        }
    }
    // 过滤掉 npx 的 -y/-Y（Windows 上已统一用 --yes 直跑 npx-cli.js，避免重复/冲突）
    #[cfg(windows)]
    let args_clean: Vec<String> = args.iter().filter(|x| *x != "-y" && *x != "-Y").cloned().collect();
    #[cfg(not(windows))]
    let args_clean = args.clone();
    // 提取包名（npx/npm/pnpm 类命令），首次未全局安装时先无窗口预装；
    // 否则下方 resolve 在真实全局根找不到 bin → 回退 npx → npx 派生孙子进程（黑窗秒闪）。
    let pkg = crate::process::extract_mcp_pkg(&args_clean)
        .unwrap_or_else(|| program.clone());
    crate::process::log_mcp(&format!(
        "[build_stdio] start {}: pkg={} program={}",
        server.id, pkg, program
    ));
    crate::process::ensure_mcp_package(&pkg).await;
    // 优先：绕过 npx，直接 `node <package-bin> <args>` 启动 MCP server，
    // 避免 npx 再 spawn 一个未继承 CREATE_NO_WINDOW 的子 node 进程（黑窗口秒闪根源）。
    let resolved = crate::process::resolve_mcp_runner(&program, &args_clean);
    let (use_resolved, prog, runner_args) = match resolved {
        Some((p, a)) => {
            crate::process::log_mcp(&format!(
                "[build_stdio] RESOLVED direct {}: prog={} args={:?}",
                server.id, p, a
            ));
            (true, p, a)
        }
        None => {
            crate::process::log_mcp(&format!(
                "[build_stdio] FALLBACK npx {}: pkg={}",
                server.id, pkg
            ));
            (false, String::new(), Vec::new())
        }
    };
    let mut command = if use_resolved {
        let mut c = tokio::process::Command::new(prog);
        c.args(runner_args);
        c
    } else {
        // 兜底：原 Windows npx/node 分支（保持 CREATE_NO_WINDOW）
        #[cfg(windows)]
        let c = {
            if matches!(
                program.as_str(),
                "npx" | "npx.cmd" | "npm" | "npm.cmd" | "pnpm" | "yarn" | "bun" | "bunx" | "deno"
            ) {
                match crate::process::find_npx_cli_js() {
                    Ok(npx_cli) => {
                        let mut n = tokio::process::Command::new("node");
                        n.arg(&npx_cli).arg("--yes");
                        n
                    }
                    Err(_) => {
                        let mut n = tokio::process::Command::new("cmd");
                        n.arg("/c").arg(&program);
                        n
                    }
                }
            } else if program.ends_with(".cmd") || program.ends_with(".bat") {
                let mut n = tokio::process::Command::new("cmd");
                n.arg("/c").arg(&program);
                n
            } else {
                tokio::process::Command::new(&program)
            }
        };
        #[cfg(not(windows))]
        let mut c = tokio::process::Command::new(&program);
        c
    };
    // 兜底分支需要追加 args；resolve 分支 runner_args 已含参数，不再追加
    if !use_resolved {
        command.args(args_clean);
    }
    #[cfg(windows)]
    {
        // 静默启动：隐藏 stdio MCP 服务（node / cmd 控制台程序）弹出的黑窗口
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(env_str) = &server.env {
        if let Ok(v) = serde_json::from_str::<Value>(env_str) {
            if let Some(obj) = v.as_object() {
                for (k, val) in obj {
                    if let Some(s) = val.as_str() {
                        command.env(k, expand_env_vars(s));
                    }
                }
            }
        }
    }
    let server_id_owned = server.id.clone();
    // 关键诊断：rmcp 0.16 的 TokioChildProcess::new 默认 Stdio::inherit() 接管 server stderr，
    // GUI 父进程没 console 会丢——MCP server 启动报错信息全无。改用 Builder 自己 spawn，
    // 把 stderr piped 后台 task 持续读，写到 %APPDATA%/com.genhub.app/mcp_stderr.<id>.log。
    use tokio::io::{AsyncBufReadExt, BufReader};
    use std::process::Stdio;
    use std::io::Write;
    let stderr_log_path = std::env::var("APPDATA")
        .ok()
        .map(|p| std::path::PathBuf::from(p).join("com.genhub.app"))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(format!("mcp_stderr.{}.log", server.id));
    // 先把上一次同 server_id 的旧日志清掉（避免混淆多次启动的错误）
    let _ = std::fs::remove_file(&stderr_log_path);
    let (transport, stderr_opt) = TokioChildProcess::builder(command)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("MCP 子进程创建失败: {}", e))?;
    if let Some(stderr) = stderr_opt {
        let log_path = stderr_log_path.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            loop {
                match reader.read_line(&mut line).await {
                    Ok(0) => break,
                    Ok(_) => {
                        if let Ok(mut f) = std::fs::OpenOptions::new()
                            .create(true).append(true).open(&log_path)
                        {
                            let _ = f.write_all(line.as_bytes());
                            let _ = f.flush();
                        }
                        line.clear();
                    }
                    Err(_) => break,
                }
            }
        });
    }
    let pid = transport.id().unwrap_or(0);
    crate::process::log_mcp(&format!(
        "[build_stdio] spawned OK: {} pid={} stderr_log={:?}",
        server_id_owned, pid, stderr_log_path
    ));
    Ok(transport)
}

/// 解析命令字符串为 (program, args)，支持引号包裹的路径（含空格）。
fn split_cmd(cmd: &str) -> (String, Vec<String>) {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    for c in cmd.chars() {
        if c == '"' || c == '\'' {
            in_q = !in_q;
            continue;
        }
        if c.is_whitespace() && !in_q {
            if !cur.is_empty() {
                parts.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    if parts.is_empty() {
        (cmd.to_string(), vec![])
    } else {
        let prog = parts.remove(0);
        (prog, parts)
    }
}

// ===== 工具定义转换 =====

fn build_def(server_id: &str, tool: &rmcp::model::Tool) -> Value {
    let name = format!("mcp__{}__{}", server_id, tool.name);
    let desc = tool.description.clone().unwrap_or_else(|| tool.name.clone());
    let schema = serde_json::to_value(&tool.input_schema)
        .unwrap_or_else(|_| json!({ "type": "object", "properties": {} }));
    let params = if schema.get("type").is_some() {
        schema
    } else {
        json!({ "type": "object", "properties": {}, "additionalProperties": true })
    };
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": format!("[MCP·{}] {}", server_id, desc),
            "parameters": params,
        }
    })
}

/// 从 CallToolResult 提取文本内容（非文本内容给占位说明）。
/// rmcp 0.16 的 Content = Annotated<RawContent>，经 Deref 可调用 RawContent::as_text()。
fn extract_content(result: &rmcp::model::CallToolResult) -> String {
    let mut out = String::new();
    for c in &result.content {
        if let Some(t) = c.as_text() {
            out.push_str(&t.text);
            out.push('\n');
        } else {
            out.push_str("[非文本内容，已忽略]\n");
        }
    }
    out.trim().to_string()
}

/// 前端查询：当前为 Agent 接入的 MCP 工具清单 + 各 server 连接状态。
#[tauri::command]
pub async fn get_mcp_tools(
    db: State<'_, Database>,
    reg: State<'_, McpRegistry>,
) -> Result<Value, String> {
    // 刷新（连接尚未接入的 server），带超时避免阻塞前端
    let _ = tokio::time::timeout(Duration::from_secs(25), reg.refresh(db.inner())).await;
    let defs = reg.cached_tool_defs().await;
    let servers = reg.status().await;
    Ok(json!({
        "count": defs.len(),
        "tools": defs,
        "servers": servers,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 临时数据库 + 临时工作目录（每个测试独立目录，避免并行冲突）
    fn test_env(tag: &str) -> (Database, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("genhub-mcp-test-{}-{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let db = Database::open_path(&dir.join("test.db")).expect("打开测试数据库失败");
        (db, dir)
    }

    /// P3 集成测试：真连 stdio filesystem MCP server，验证 工具发现 → 定义注入 → 工具调用 全链路。
    /// 依赖 npx（首次运行会下载 @modelcontextprotocol/server-filesystem，需网络）。
    #[tokio::test]
    async fn mcp_stdio_full_chain() {
        let (db, dir) = test_env("full-chain");
        std::fs::write(dir.join("hello.txt"), "genhub-mcp-test-42").unwrap();

        // 注册一个 stdio filesystem server
        db.add_mcp_server(
            "fs-test".into(),
            "测试文件系统".into(),
            "stdio".into(),
            Some("npx".into()),
            Some(format!("[\"-y\", \"@modelcontextprotocol/server-filesystem\", \"{}\"]", dir.to_string_lossy().replace('\\', "\\\\"))),
            None,
            None,
            None,
        )
        .expect("插入 MCP server 失败");

        // 1) refresh：连接 server 并发现工具
        let reg = McpRegistry::default();
        let refresh_fut = reg.refresh(&db);
        let refreshed = tokio::time::timeout(Duration::from_secs(120), refresh_fut).await;
        assert!(refreshed.is_ok(), "refresh 超时（npx 下载/启动过慢？）");

        // 2) 工具定义已缓存，且本测试注册的 fs-test server 工具命名为 mcp__fs-test__*
        //    （环境可能还自动注册了其它 server，如 memory/puppeteer/slack，不应因此失败）
        let defs = reg.cached_tool_defs().await;
        assert!(!defs.is_empty(), "未发现任何 MCP 工具");
        let fs_defs: Vec<_> = defs
            .iter()
            .filter(|d| {
                d["function"]["name"]
                    .as_str()
                    .unwrap_or_default()
                    .starts_with("mcp__fs-test__")
            })
            .collect();
        assert!(!fs_defs.is_empty(), "未发现 fs-test server 的工具");
        for d in &fs_defs {
            let name = d["function"]["name"].as_str().unwrap_or_default();
            assert!(name.starts_with("mcp__fs-test__"), "工具名格式错误: {}", name);
        }
        let has_list = defs.iter().any(|d| d["function"]["name"] == "mcp__fs-test__list_directory");
        let has_read = defs.iter().any(|d| d["function"]["name"] == "mcp__fs-test__read_text_file");
        assert!(has_list, "缺少 list_directory 工具");
        assert!(has_read, "缺少 read_text_file 工具");
        eprintln!("[test] 发现 {} 个 MCP 工具", defs.len());

        // 3) 真实调用：list_directory 应包含 hello.txt
        let listing = reg
            .call_tool(&db, "mcp__fs-test__list_directory", json!({ "path": dir.to_string_lossy() }))
            .await
            .expect("list_directory 调用失败");
        assert!(listing.contains("hello.txt"), "目录列表未包含测试文件: {}", listing);

        // 4) 真实调用：read_text_file 应读到文件内容
        let content = reg
            .call_tool(&db, "mcp__fs-test__read_text_file", json!({ "path": dir.join("hello.txt").to_string_lossy() }))
            .await
            .expect("read_text_file 调用失败");
        assert!(content.contains("genhub-mcp-test-42"), "文件内容不符: {}", content);

        // 5) 状态查询应显示该 server 正常
        let status = reg.status().await;
        let fs_status = status.iter().find(|s| s["server_id"] == "fs-test").expect("status 缺少 fs-test");
        assert!(fs_status["tool_count"].as_i64().unwrap_or(0) > 0, "fs-test 工具数应 > 0");

        eprintln!("[test] P3 MCP 全链路测试通过 ✅");
    }

    /// 单元测试：非法工具名 / 不存在的 server 应返回明确错误
    #[tokio::test]
    async fn mcp_call_tool_error_paths() {
        let (db, _dir) = test_env("errors");
        let reg = McpRegistry::default();

        let err = reg.call_tool(&db, "not_mcp_tool", json!({})).await.unwrap_err();
        assert!(err.contains("非法"), "应报非法工具名: {}", err);

        let err = reg.call_tool(&db, "mcp__no_such_server__foo", json!({})).await.unwrap_err();
        assert!(err.contains("找不到"), "应报找不到 server: {}", err);
    }

    /// 临时诊断：直接 spawn cmd /c npx，验证 stdio 握手链路
    #[tokio::test]
    async fn debug_stdio_spawn() {
        use tokio::io::{AsyncWriteExt, AsyncBufReadExt, BufReader};
        let dir = std::env::temp_dir().join("genhub-mcp-debug");
        std::fs::create_dir_all(&dir).unwrap();
        let mut cmd = tokio::process::Command::new("cmd");
        cmd.arg("/c").arg("npx").arg("-y").arg("@modelcontextprotocol/server-filesystem").arg(dir.to_string_lossy().to_string());
        cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        let mut child = cmd.spawn().expect("spawn 失败");
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut reader = BufReader::new(stdout);
        let init = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{},\"clientInfo\":{\"name\":\"t\",\"version\":\"1\"}}}\n";
        stdin.write_all(init.as_bytes()).await.unwrap();
        stdin.flush().await.unwrap();
        let mut line = String::new();
        match tokio::time::timeout(Duration::from_secs(45), reader.read_line(&mut line)).await {
            Ok(Ok(n)) if n > 0 => eprintln!("[debug] 握手响应前 {} 字节: {}", n.min(200), &line[..line.len().min(200)]),
            Ok(Ok(_)) => panic!("[debug] 读到 EOF（子进程退出）"),
            Ok(Err(e)) => panic!("[debug] 读取失败: {}", e),
            Err(_) => panic!("[debug] 45s 无响应——握手挂起"),
        }
        let _ = child.kill().await;
    }

    /// 验证「刷新工具」功能的核心：刷新后发现工具并能被面板读取。
    /// 直接调用与 Tauri 命令相同的 group_discovered_tools（不依赖 Window），
    /// 确认对活 filesystem server 真连后，按 server 分组的工具清单正确（list_directory 等）。
    /// 注：显示走内存注册表（不落 mcp_server_tools——该表 tool_id 有 FK→cli_tools，MCP 动态工具名非 cli_tools）。
    #[tokio::test]
    async fn mcp_tools_visible_after_refresh() {
        let (db, dir) = test_env("persist");
        std::fs::write(dir.join("hello.txt"), "genhub-persist-42").unwrap();
        db.add_mcp_server(
            "fs-p".into(),
            "持久化测试".into(),
            "stdio".into(),
            Some("npx".into()),
            Some(format!(
                "[\"-y\", \"@modelcontextprotocol/server-filesystem\", \"{}\"]",
                dir.to_string_lossy().replace('\\', "\\\\")
            )),
            None,
            None,
            None,
        )
        .expect("插入 MCP server 失败");

        let reg = McpRegistry::default();
        let _ = tokio::time::timeout(Duration::from_secs(120), reg.refresh(&db)).await;

        // 与 refresh_mcp_tools 命令相同的分组逻辑（面板读取源）
        let summary = crate::commands::mcp_cmd::group_discovered_tools(&reg).await;
        eprintln!("[test] discover summary: {}", summary);

        let servers = summary.get("servers").expect("应有 servers 字段");
        let fs_tools = servers
            .get("fs-p")
            .and_then(|v| v.as_array())
            .expect("fs-p server 应有工具列表");
        let names: Vec<String> = fs_tools.iter().map(|t| t.as_str().unwrap().to_string()).collect();
        assert!(
            names.iter().any(|n| n == "list_directory"),
            "应包含 list_directory: {:?}",
            names
        );
        assert!(
            names.iter().any(|n| n == "read_text_file"),
            "应包含 read_text_file: {:?}",
            names
        );
        eprintln!("[test] MCP 工具发现验证通过 ✅ (fs-p 共 {} 个工具)", names.len());
    }
}
