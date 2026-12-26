//! core_memory 插件：长期记忆类内置工具的实体实现（memory_search / memory_write）。
//!
//! 复用 `crate::commands::embed::embed` 做语义向量化，再读写 `Database` 的向量库。
//! 行为与原 `execute_builtin_tool` 分支完全一致。

use crate::commands::embed::embed;
use crate::db::Database;
use serde_json::Value;
use tauri::Window;

pub(crate) async fn memory_search(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let top_k = args.get("top_k").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
    if query.trim().is_empty() {
        return "memory_search 需要 query 参数。".to_string();
    }
    match embed(&query, db).await {
        Ok(qvec) => {
            let hits = db.recall_embeddings(&qvec, top_k, None);
            if hits.is_empty() {
                "未找到相关记忆。".to_string()
            } else {
                let lines: Vec<String> = hits
                    .iter()
                    .enumerate()
                    .map(|(i, (c, s))| format!("{}. [相似度 {:.2}] {}", i + 1, s, c))
                    .collect();
                format!("【相关记忆召回 Top {}】\n{}", hits.len(), lines.join("\n"))
            }
        }
        Err(e) => format!("记忆召回失败：{}（请确认已在设置中配置 eaKe API 的 embedding key）", e),
    }
}

pub(crate) async fn memory_write(
    _window: &Window,
    db: &Database,
    args: &Value,
) -> String {
    let fact = args.get("fact").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if fact.trim().is_empty() {
        return "memory_write 需要 fact 参数。".to_string();
    }
    match embed(&fact, db).await {
        Ok(vec) => {
            let model = db.get_embedding_config().map(|c| c.model).unwrap_or_default();
            match db.insert_embedding("memory", None, &fact, &vec, &model) {
                Ok(_) => format!("已记住：{}", fact),
                Err(e) => format!("写入记忆失败：{}", e),
            }
        }
        Err(e) => format!("记忆写入失败：{}（请确认已在设置中配置 eaKe API 的 embedding key）", e),
    }
}
