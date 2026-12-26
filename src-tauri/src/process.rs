// 进程管理器：启动/停止 MCP 服务器子进程
// 由于 std::process::Child 不是 Send，我们只存 PID，不持有 Child 句柄
// 运行时通过 PID 杀进程

use dashmap::DashMap;
use std::os::windows::process::CommandExt;
use std::process::Stdio;
use std::sync::LazyLock;
use tokio::process::Command;

/// 全局 MCP 进程 PID 表：server_id -> pid
pub static MCP_PIDS: LazyLock<DashMap<String, u32>, fn() -> DashMap<String, u32>> =
    LazyLock::new(DashMap::new);

/// 从命令行参数 JSON 数组字符串解析为 Vec<String>
fn parse_args(args_str: &Option<String>) -> Vec<String> {
    match args_str {
        Some(s) if !s.is_empty() => {
            serde_json::from_str::<Vec<String>>(s).unwrap_or_else(|_| vec![])
        }
        _ => vec![],
    }
}

/// 查找 npx-cli.js 的绝对路径
/// Windows 上 npx.cmd 在 cmd 子进程里会触发 "此时不应有 )" 错误（cmd 8.0 解析 bug），
/// 所以我们绕过 npx.cmd，直接用 node 执行 npx-cli.js
pub fn find_npx_cli_js() -> Result<String, String> {
    // 候选路径：系统 Nodejs 安装目录
    let candidates = [
        r"E:\Nodejs\nodejs\node_modules\npm\bin\npx-cli.js",
        r"C:\Program Files\nodejs\node_modules\npm\bin\npx-cli.js",
        r"C:\Program Files (x86)\nodejs\node_modules\npm\bin\npx-cli.js",
    ];
    for path in &candidates {
        if std::path::Path::new(path).exists() {
            return Ok(path.to_string());
        }
    }
    // 回退：尝试用 `where node` 找 node 安装目录
    if let Ok(output) = std::process::Command::new("where").arg("node").creation_flags(0x08000000).output() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if let Some(node_exe) = stdout.lines().next() {
            // node.exe → ../node_modules/npm/bin/npx-cli.js
            if let Some(parent) = std::path::Path::new(node_exe.trim()).parent() {
                let candidate = parent.join("node_modules").join("npm").join("bin").join("npx-cli.js");
                if candidate.exists() {
                    return Ok(candidate.to_string_lossy().to_string());
                }
            }
        }
    }
    Err("未找到 npx-cli.js，请确认 Node.js 安装正确".to_string())
}

/// 从 MCP server 的 args 里提取包名（command 多为 "npx"，真正包名在 args，如 -y @modelcontextprotocol/server-filesystem）
pub(crate) fn extract_mcp_pkg(args: &[String]) -> Option<String> {
    for a in args {
        let s = a.trim();
        if s.is_empty() {
            continue;
        }
        let is_path = s.contains('\\')
            || s.contains(':')
            || s.starts_with("./")
            || s.starts_with("../")
            || s.starts_with('/');
        if is_path {
            continue;
        }
        if s.starts_with('@') {
            let parts: Vec<&str> = s.splitn(2, '/').collect();
            if parts.len() == 2 && !parts[1].is_empty() {
                return Some(s.to_string());
            }
        } else if s.contains('/') && s.split('/').count() == 2 {
            return Some(s.to_string());
        }
    }
    None
}

/// npm bin 目录 / 全局根目录的查询都会派生瞬态子进程（where / node npm-cli.js），
/// 每次 MCP server 启动都重查会连续弹出黑窗口并拖慢启动。进程内只查一次即可。
static NPM_BIN_DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
static NPM_GLOBAL_ROOT: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();

/// 查找 npm 的 bin 脚本目录（含 npm-cli.js / npx-cli.js）
fn npm_bin_dir_uncached() -> Option<std::path::PathBuf> {
    let candidates = [
        r"E:\Nodejs\nodejs\node_modules\npm\bin",
        r"C:\Program Files\nodejs\node_modules\npm\bin",
        r"C:\Program Files (x86)\nodejs\node_modules\npm\bin",
    ];
    for c in &candidates {
        if std::path::Path::new(c).exists() {
            return Some(std::path::PathBuf::from(c));
        }
    }
    if let Ok(output) = std::process::Command::new("where").arg("node").creation_flags(0x08000000).output() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if let Some(node_exe) = stdout.lines().next() {
            if let Some(parent) = std::path::Path::new(node_exe.trim()).parent() {
                let candidate = parent.join("node_modules").join("npm").join("bin");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn npm_bin_dir() -> Option<std::path::PathBuf> {
    NPM_BIN_DIR.get_or_init(npm_bin_dir_uncached).clone()
}

fn npm_global_root() -> Option<std::path::PathBuf> {
    NPM_GLOBAL_ROOT.get_or_init(npm_global_root_uncached).clone()
}

/// 查询 npm 真实全局 node_modules 根目录（node <npm-cli.js> root -g），
/// 不硬编码 %APPDATA%/npm，兼容用户把 npm prefix 配到其他盘（如 E:\Nodejs）的情况。
/// 之前硬编码 %APPDATA%/npm 会导致：ensure_mcp_package 用 `npm install -g` 装到真实 prefix，
/// 而 resolve_mcp_runner 去 %APPDATA%/npm 找不到包 → 回退 npx → 黑窗口秒闪。
fn npm_global_root_uncached() -> Option<std::path::PathBuf> {
    let npm_cli = npm_bin_dir()?.join("npm-cli.js");
    if !npm_cli.exists() {
        return None;
    }
    let mut cmd = std::process::Command::new("node");
    cmd.arg(&npm_cli).arg("root").arg("-g");
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW：仅隐藏窗口，stdout 仍可读取
    cmd.stdin(Stdio::null());
    match cmd.output() {
        Ok(out) if out.status.success() => {
            let s = String::from_utf8_lossy(&out.stdout);
            let p = s.lines().next().unwrap_or("").trim().to_string();
            if p.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(p))
            }
        }
        _ => None,
    }
}

/// 诊断日志：记录 MCP 启动走的路径（直跑 bin 还是回退 npx），便于真机排查黑窗。
/// 写到 %APPDATA%/com.genhub.app/mcp_startup.log
pub(crate) fn log_mcp(msg: &str) {
    if let Ok(apd) = std::env::var("APPDATA") {
        let dir = std::path::Path::new(&apd).join("com.genhub.app");
        let _ = std::fs::create_dir_all(&dir);
        let log = dir.join("mcp_startup.log");
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!("[{}] {}\n", secs, msg);
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

/// 展开 %VAR% 形式的环境变量（Windows 风格，跨平台安全：无 % 直接返回）
fn expand_env_vars(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        if chars[i] == '%' {
            let mut j = i + 1;
            while j < n && chars[j] != '%' {
                j += 1;
            }
            if j < n {
                let name: String = chars[i + 1..j].iter().collect();
                match std::env::var(&name) {
                    Ok(val) => out.push_str(&val),
                    Err(_) => {
                        out.push('%');
                        out.extend(chars[i + 1..=j].iter());
                    }
                }
                i = j + 1;
            } else {
                out.extend(chars[i..].iter());
                break;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// 解析 MCP 包的真实可执行入口（bin），绕过 npx 的二次 spawn 黑窗。
/// 返回 (program, args)：program 通常是 "node"，args 以 bin 路径开头。
/// 仅在 command 为 npx/npm 类且能从 args 提取到包名时返回 Some；否则返回 None（交给调用方兜底）。
/// 关键点：直接 `node <package-bin> <args>` 启动 MCP server，避免 npx 再 spawn 一个
/// 未继承 CREATE_NO_WINDOW 的子 node 进程（那正是黑窗口秒闪的根源）。
pub(crate) fn resolve_mcp_runner(command: &str, args: &[String]) -> Option<(String, Vec<String>)> {
    let is_npx = matches!(
        command,
        "npx" | "npx.cmd" | "npm" | "npm.cmd" | "pnpm" | "yarn" | "bun" | "bunx" | "deno"
    );
    if !is_npx {
        return None;
    }
    let pkg = extract_mcp_pkg(args)?;
    // 全局 node_modules 根目录：用 npm 真实全局根（兼容 prefix 配到其他盘），
    // 回退到 %APPDATA%/npm/node_modules
    let global_root = npm_global_root().unwrap_or_else(|| {
        let apd = std::env::var("APPDATA").unwrap_or_default();
        std::path::Path::new(&apd).join("npm").join("node_modules")
    });
    let pkg_dir = if pkg.starts_with('@') {
        let parts: Vec<&str> = pkg.splitn(2, '/').collect();
        global_root.join(parts[0]).join(parts[1])
    } else if pkg.contains('/') {
        let parts: Vec<&str> = pkg.splitn(2, '/').collect();
        global_root.join(parts[0]).join(parts[1])
    } else {
        global_root.join(&pkg)
    };
    let pkg_json = pkg_dir.join("package.json");
    let content = std::fs::read_to_string(&pkg_json).ok()?;
    let v: serde_json::Value = serde_json::from_str(&content).ok()?;
    let bin = v.get("bin")?;
    let bin_rel: String = match bin {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => {
            let base = pkg.split('/').last().unwrap_or(&pkg);
            let mut chosen: Option<String> = None;
            for (k, val) in o {
                if k == base {
                    chosen = val.as_str().map(|s| s.to_string());
                    break;
                }
            }
            if chosen.is_none() {
                for (k, val) in o {
                    if k.contains(base) {
                        chosen = val.as_str().map(|s| s.to_string());
                        break;
                    }
                }
            }
            chosen.or_else(|| o.values().next().and_then(|v| v.as_str().map(|s| s.to_string())))?
        }
        _ => return None,
    };
    if bin_rel.is_empty() {
        return None;
    }
    let bin_path = pkg_dir.join(&bin_rel);
    if !bin_path.exists() {
        return None;
    }
    // server args：去掉 -y/-Y 与包名 token，并展开环境变量（如 %USERPROFILE%）
    let server_args: Vec<String> = args
        .iter()
        .filter(|x| *x != "-y" && *x != "-Y" && x.as_str() != pkg)
        .map(|x| expand_env_vars(x))
        .collect();
    let mut full = vec![bin_path.to_string_lossy().to_string()];
    full.extend(server_args);
    Some(("node".to_string(), full))
}

/// 自动确保 MCP 包已全局安装（无黑窗）：缺失时后台 `node npm-cli.js install -g`，
/// 直接用 node 跑 npm-cli.js（不走 npm.cmd），CREATE_NO_WINDOW 让整条安装链无窗口。
pub async fn ensure_mcp_package(pkg: &str) {
    let apd = std::env::var("APPDATA").unwrap_or_default();
    if apd.is_empty() {
        return;
    }
    let npm_modules = npm_global_root().unwrap_or_else(|| {
        std::path::Path::new(&apd).join("npm").join("node_modules")
    });
    let pkg_dir = if pkg.starts_with('@') {
        let parts: Vec<&str> = pkg.splitn(2, '/').collect();
        npm_modules.join(parts[0]).join(parts[1])
    } else {
        npm_modules.join(pkg)
    };
    if pkg_dir.exists() {
        return;
    }
    // 优先用 node 直接跑 npm-cli.js，避免 npm.cmd → node 的二次 cmd 子进程闪窗
    let npm_cli = npm_bin_dir().map(|d| d.join("npm-cli.js"));
    let mut cmd = match npm_cli {
        Some(ref p) if p.exists() => {
            let mut c = Command::new("node");
            c.arg(p);
            c
        }
        _ => {
            let mut c = Command::new("cmd");
            c.args(["/c", "npm"]);
            c
        }
    };
    cmd.args([
        "install",
        "-g",
        pkg,
        "--no-audit",
        "--no-fund",
        "--silent",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let _ = cmd.output().await;
}

/// 启动单个 MCP 服务器进程，返回 PID
pub async fn start_mcp_process(
    server_id: &str,
    command: &str,
    args: &[String],
) -> Result<u32, String> {
    // command 通常是 "npx"，真正的包名在 args 里（如 -y @modelcontextprotocol/server-filesystem）
    let pkg = extract_mcp_pkg(args).unwrap_or_else(|| command.to_string());
    log_mcp(&format!("start {}: pkg={} cmd={}", server_id, pkg, command));
    // 自动确保全局已安装（用户机器 npm 可用；node npm-cli.js install -g 带 CREATE_NO_WINDOW，无黑窗）
    ensure_mcp_package(&pkg).await;
    log_mcp(&format!(
        "  after ensure: npm_global_root={:?} pkg_dir_exists={}",
        npm_global_root(),
        {
            let r = npm_global_root();
            let base = r.clone().unwrap_or_else(|| {
                let apd = std::env::var("APPDATA").unwrap_or_default();
                std::path::Path::new(&apd).join("npm").join("node_modules")
            });
            if pkg.starts_with('@') {
                let parts: Vec<&str> = pkg.splitn(2, '/').collect();
                base.join(parts[0]).join(parts[1]).exists()
            } else {
                base.join(&pkg).exists()
            }
        }
    ));
    // 优先：绕过 npx，直接 `node <package-bin> <args>`（无二次 spawn 黑窗）
    if let Some((prog, runner_args)) = resolve_mcp_runner(command, args) {
        log_mcp(&format!(
            "  RESOLVED direct: prog={} args={:?}",
            prog, runner_args
        ));
        let mut cmd = Command::new(prog);
        cmd.args(runner_args);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let child = cmd.spawn().map_err(|e| format!("启动失败: {}", e))?;
        let pid = child.id().ok_or("无法获取 PID")?;
        MCP_PIDS.insert(server_id.to_string(), pid);
        return Ok(pid);
    }
    // 兜底：node + npx-cli.js（极少数解析失败场景，仍有极小概率闪窗，但保证可用）
    log_mcp(&format!("  FALLBACK to npx (resolve failed) for {}", pkg));
    let npx_cli = find_npx_cli_js()?;
    let mut npx_args: Vec<String> = vec!["--yes".to_string()];
    for x in args {
        if x != "-y" && x != "-Y" {
            npx_args.push(x.clone());
        }
    }
    let mut cmd = Command::new("node");
    cmd.arg(&npx_cli).args(&npx_args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let child = cmd.spawn().map_err(|e| format!("启动失败: {}", e))?;
    let pid = child.id().ok_or("无法获取 PID")?;

    // 记录 PID（MCP 是长时间运行进程，不等待）
    MCP_PIDS.insert(server_id.to_string(), pid);

    Ok(pid)
}

/// 杀掉指定 PID 的进程，返回是否成功
pub async fn kill_pid(pid: u32) -> bool {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/F", "/PID", &pid.to_string()]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW：杀进程时不再闪黑窗
    let output = cmd
        .output()
        .await
        .ok();
    output.map(|o| o.status.success()).unwrap_or(false)
}

/// 启动所有 enabled 的 stdio MCP 服务器
pub async fn start_all_enabled(servers: Vec<crate::mcp::McpServer>) -> (Vec<String>, Vec<String>) {
    let mut success = vec![];
    let mut failed = vec![];

    for s in servers.into_iter().filter(|s| s.enabled) {
        let transport = &s.transport;
        if transport == "stdio" {
            if let Some(ref cmd) = s.command {
                if cmd.is_empty() { continue; }
                let args = parse_args(&s.args);
                match start_mcp_process(&s.id, cmd, &args).await {
                    Ok(pid) => { success.push(format!("{} (PID {})", s.name, pid)); }
                    Err(e) => { failed.push(format!("{}: {}", s.name, e)); }
                }
            } else {
                failed.push(format!("{}: 缺少命令", s.name));
            }
        }
        // sse/http 暂时跳过
    }

    (success, failed)
}

/// 停止所有正在运行的 MCP 进程
pub async fn stop_all_running(servers: Vec<crate::mcp::McpServer>) -> Vec<String> {
    let mut stopped = vec![];

    for s in servers.into_iter().filter(|s| s.pid.is_some()) {
        if let Some(pid) = s.pid {
            let killed = kill_pid(pid).await;
            MCP_PIDS.remove(&s.id);
            if killed {
                stopped.push(format!("{} (PID {})", s.name, pid));
            } else {
                stopped.push(format!("{} (已退出)", s.name));
            }
        }
    }

    stopped
}
