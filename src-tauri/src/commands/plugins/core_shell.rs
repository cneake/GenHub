//! core_shell 插件：命令执行内置工具的实体实现（run_command）。
//!
//! 复用 `harness_tools` 的 `pub(crate)` 共享 helper：路径沙箱（虽命令不直接过路径沙箱，
//! 但工作目录来自沙箱根）、高危命令黑名单、权限门控、输出截断。行为与原分支完全一致。

use crate::commands::harness_tools::{
    check_command_blacklist, check_permission, display_path, resolve_workdir, truncate_output_with,
    COMMAND_MAX_OUTPUT_CHARS, KEY_CMD_DENY,
};
use crate::db::Database;
use serde_json::Value;
use std::process::Stdio;
use tauri::Window;

pub(crate) async fn run_command(
    window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let command = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
    if command.trim().is_empty() {
        return "command 不能为空。".to_string();
    }
    let timeout_secs = args
        .get("timeout_secs")
        .and_then(|v| v.as_u64())
        .unwrap_or(60)
        .clamp(5, 300);
    let summary = format!("执行命令（工作目录 {}）: {}", display_path(&workdir), command);
    // 高危命令黑名单（含用户自定义禁用名单）：auto 模式也拦截
    let user_deny = db.get_setting(KEY_CMD_DENY).ok().flatten().unwrap_or_default();
    if let Some(reason) = check_command_blacklist(command, &user_deny) {
        return format!("命令被安全策略拦截（{reason}）: {}", command);
    }
    if !check_permission(window, db, "run_command", &summary, None).await {
        return "用户拒绝了本次命令执行。".to_string();
    }

    let mut cmd = tokio::process::Command::new("cmd");
    cmd.arg("/C").arg(command).current_dir(&workdir);

    // Windows: 隐藏控制台窗口
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return format!("命令启动失败: {}", e),
    };

    match tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs),
        child.wait_with_output(),
    )
    .await
    {
        Ok(Ok(out)) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let code = out.status.code().unwrap_or(-1);
            let mut combined = String::new();
            if !stdout.trim().is_empty() {
                combined.push_str(&format!("--- stdout ---\n{}", stdout));
            }
            if !stderr.trim().is_empty() {
                combined.push_str(&format!("\n--- stderr ---\n{}", stderr));
            }
            if combined.is_empty() {
                combined = "(无输出)".to_string();
            }
            format!("[退出码 {}]\n{}", code, truncate_output_with(&combined, COMMAND_MAX_OUTPUT_CHARS))
        }
        Ok(Err(e)) => format!("命令执行出错: {}", e),
        Err(_) => format!("命令超时（{} 秒），已放弃等待（进程可能仍在后台运行）", timeout_secs),
    }
}
