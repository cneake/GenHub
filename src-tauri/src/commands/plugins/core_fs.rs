//! core_fs 插件：文件系统类内置工具的实体实现（read/write/edit/list/grep/find）。
//!
//! 每个工具是独立的 `async fn`，统一签名 `(window, db, args) -> String`，
//! 直接复用 `harness_tools` 的 `pub(crate)` 共享 helper（路径沙箱、权限门控、
//! 备份/diff、输出截断、递归遍历）。行为与原 `execute_builtin_tool` 分支完全一致。

use crate::commands::harness_tools::{
    backup_for_write, check_permission, display_path, glob_filter, make_diff, resolve_path,
    resolve_workdir, truncate_output, walk_files,
};
use crate::db::Database;
use serde_json::Value;
use std::path::Path;
use tauri::Window;

pub(crate) async fn read_file(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let full = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    match std::fs::read_to_string(&full) {
        Ok(content) => {
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0).max(1) as usize;
            let limit = args.get("limit").and_then(|v| v.as_u64()).map(|v| v as usize);
            let lines: Vec<&str> = content.lines().collect();
            let total = lines.len();
            let start = (offset - 1).min(total);
            let end = limit.map(|l| (start + l).min(total)).unwrap_or(total);
            let body: Vec<String> = lines[start..end]
                .iter()
                .enumerate()
                .map(|(i, l)| format!("{:>6} | {}", start + i + 1, l))
                .collect();
            let numbered = body.join("\n");
            format!(
                "[{} 共 {} 行，显示第 {}-{} 行]\n{}",
                display_path(&full),
                total,
                start + 1,
                end,
                truncate_output(&numbered)
            )
        }
        Err(e) => format!("读取失败 {}: {}", display_path(&full), e),
    }
}

pub(crate) async fn write_file(
    window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
    let full = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    // 写前自动备份（已存在时）+ 生成 diff 预览
    let (backup, old_content) = match backup_for_write(&workdir, &full) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let diff = match &old_content {
        Some(old) => make_diff(old, content),
        None => "（新文件）".to_string(),
    };
    let backup_disp = backup.as_ref().map(|b| display_path(b)).unwrap_or_default();
    let mut summary = format!("写入文件 {}（{} 字节）", display_path(&full), content.len());
    if !backup_disp.is_empty() {
        summary.push_str(&format!("，原文件已备份到 {}", backup_disp));
    }
    if !check_permission(window, db, "write_file", &summary, Some(serde_json::json!({
        "diff": diff,
        "backup": backup_disp,
    }))).await {
        return "用户拒绝了本次写文件操作。".to_string();
    }
    if let Some(parent) = full.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return format!("创建目录失败 {}: {}", parent.display(), e);
        }
    }
    match std::fs::write(&full, content) {
        Ok(_) => {
            let mut msg = format!("已写入 {}（{} 字节）", display_path(&full), content.len());
            if !backup_disp.is_empty() {
                msg.push_str(&format!("；原文件备份于 {}", backup_disp));
            }
            msg
        }
        Err(e) => format!("写入失败 {}: {}", display_path(&full), e),
    }
}

pub(crate) async fn edit_file(
    window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let old = args.get("old_string").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new_string").and_then(|v| v.as_str()).unwrap_or("");
    let full = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if old.is_empty() {
        return "old_string 不能为空。".to_string();
    }
    let content = match std::fs::read_to_string(&full) {
        Ok(c) => c,
        Err(e) => return format!("读取失败 {}: {}", display_path(&full), e),
    };
    let count = content.matches(old).count();
    if count == 0 {
        return format!("未在 {} 中找到 old_string，请先 read_file 确认内容。", display_path(&full));
    }
    if count > 1 {
        return format!("old_string 在 {} 中出现 {} 次，不唯一。请扩大上下文使其唯一。", display_path(&full), count);
    }
    let updated = content.replacen(old, new, 1);
    // 写前自动备份 + diff 预览
    let (backup, _) = match backup_for_write(&workdir, &full) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let diff = make_diff(&content, &updated);
    let backup_disp = backup.as_ref().map(|b| display_path(b)).unwrap_or_default();
    let mut summary = format!("编辑文件 {}：替换 {} 字符 → {} 字符", display_path(&full), old.len(), new.len());
    if !backup_disp.is_empty() {
        summary.push_str(&format!("，原文件已备份到 {}", backup_disp));
    }
    if !check_permission(window, db, "edit_file", &summary, Some(serde_json::json!({
        "diff": diff,
        "backup": backup_disp,
    }))).await {
        return "用户拒绝了本次编辑操作。".to_string();
    }
    match std::fs::write(&full, updated) {
        Ok(_) => {
            let mut msg = format!("已编辑 {}（1 处替换）", display_path(&full));
            if !backup_disp.is_empty() {
                msg.push_str(&format!("；原文件备份于 {}", backup_disp));
            }
            msg
        }
        Err(e) => format!("写入失败 {}: {}", display_path(&full), e),
    }
}

pub(crate) async fn list_dir(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let full = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    match std::fs::read_dir(&full) {
        Ok(entries) => {
            let mut items: Vec<String> = Vec::new();
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                let meta = entry.metadata().ok();
                let kind = if meta.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
                    "DIR "
                } else {
                    "FILE"
                };
                let size = meta.map(|m| m.len()).unwrap_or(0);
                items.push(format!("{} {:>10}  {}", kind, size, name));
            }
            if items.is_empty() {
                format!("[{} 为空目录]", display_path(&full))
            } else {
                format!("[{} 共 {} 项]\n{}", display_path(&full), items.len(), items.join("\n"))
            }
        }
        Err(e) => format!("读取目录失败 {}: {}", display_path(&full), e),
    }
}

pub(crate) async fn grep_files(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let glob = args.get("glob").and_then(|v| v.as_str()).unwrap_or("");
    if pattern.is_empty() {
        return "pattern 不能为空。".to_string();
    }
    let re = match regex::Regex::new(pattern) {
        Ok(r) => r,
        Err(e) => return format!("正则表达式无效: {}", e),
    };
    let root = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut matches_out: Vec<String> = Vec::new();
    let mut walked = 0usize;
    walk_files(&root, &mut |file: &Path| {
        walked += 1;
        if matches_out.len() >= crate::commands::harness_tools::GREP_MAX_MATCHES {
            return;
        }
        if let Some(g) = glob_filter(glob) {
            let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
            if !name.contains(&g) {
                return;
            }
        }
        if let Ok(meta) = file.metadata() {
            if meta.len() > crate::commands::harness_tools::GREP_MAX_FILE_BYTES || meta.len() == 0 {
                return;
            }
        }
        if let Ok(content) = std::fs::read_to_string(file) {
            for (i, line) in content.lines().enumerate() {
                if re.is_match(line) {
                    matches_out.push(format!("{}:{}: {}", display_path(file), i + 1, line.trim()));
                    if matches_out.len() >= crate::commands::harness_tools::GREP_MAX_MATCHES {
                        break;
                    }
                }
            }
        }
    });
    if matches_out.is_empty() {
        format!("在 {} 下未匹配到（扫描约 {} 个文件）", display_path(&root), walked)
    } else {
        format!(
            "{} 个匹配（上限 {}）:\n{}",
            matches_out.len(),
            crate::commands::harness_tools::GREP_MAX_MATCHES,
            matches_out.join("\n")
        )
    }
}

pub(crate) async fn find_files(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let workdir = resolve_workdir(db);
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    if query.is_empty() {
        return "query 不能为空。".to_string();
    }
    let root = match resolve_path(&workdir, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut hits: Vec<String> = Vec::new();
    let mut walked = 0usize;
    walk_files(&root, &mut |file: &Path| {
        walked += 1;
        if hits.len() >= crate::commands::harness_tools::FIND_MAX_RESULTS {
            return;
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if name.contains(&query) {
            let size = file.metadata().map(|m| m.len()).unwrap_or(0);
            hits.push(format!("{}（{} 字节）", display_path(file), size));
        }
    });
    if hits.is_empty() {
        format!("在 {} 下未找到文件名包含 \"{}\" 的文件（扫描约 {} 个文件）", display_path(&root), query, walked)
    } else {
        format!("找到 {} 个（上限 {}）:\n{}", hits.len(), crate::commands::harness_tools::FIND_MAX_RESULTS, hits.join("\n"))
    }
}
