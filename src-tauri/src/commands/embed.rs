// Phase B: embedding 调用（真向量库）
// 复用 db 里配置的 embedding provider + model，支持：
// 1) 通用 OpenAI 兼容 /embeddings（如统一中转、OpenAI、SiliconFlow 等）
// 2) 火山方舟 doubao-embedding-vision 多模态接口 /embeddings/multimodal（纯文本输入）
// 零新增重依赖（reqwest 已在 Cargo.toml）。

use serde_json::json;

use crate::db::Database;

/// 判断当前 provider/model 是否走火山方舟多模态 embedding 接口
fn is_volcano_multimodal(base_url: &str, model: &str) -> bool {
    let host = base_url.to_lowercase();
    host.contains("ark.cn-beijing.volces.com/api/v3")
        && model.starts_with("doubao-embedding-vision")
}

/// 把一段文本转成向量。失败回传 Err（如未配置 api_key / 网络错误 / 模型不可用）。
pub async fn embed(text: &str, db: &Database) -> Result<Vec<f32>, String> {
    let cfg = db.get_embedding_config()?;
    if cfg.api_key.trim().is_empty() {
        return Err("embedding api_key 未配置（请在设置里填好所选 provider 的 key）".into());
    }

    let is_multimodal = is_volcano_multimodal(&cfg.base_url, &cfg.model);
    let client = reqwest::Client::new();

    let resp = if is_multimodal {
        // 火山方舟多模态 embedding：端点 /embeddings/multimodal，input 为对象数组
        client
            .post(format!("{}/embeddings/multimodal", cfg.base_url.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {}", cfg.api_key))
            .json(&json!({
                "model": cfg.model,
                "encoding_format": "float",
                "dimensions": 1024,
                "input": [{"type": "text", "text": text}]
            }))
            .send()
            .await
            .map_err(|e| format!("embedding 请求失败: {}", e))?
    } else {
        // 通用 OpenAI 兼容接口
        client
            .post(format!("{}/embeddings", cfg.base_url.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {}", cfg.api_key))
            .json(&json!({ "model": cfg.model, "input": text }))
            .send()
            .await
            .map_err(|e| format!("embedding 请求失败: {}", e))?
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("embedding HTTP {}: {}", status, body));
    }

    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("embedding 响应解析失败: {}", e))?;

    // 解析 embedding 数组：通用格式 data[0].embedding；火山多模态格式 data.embedding
    let arr = if is_multimodal {
        v.get("data")
            .and_then(|d| d.get("embedding"))
            .and_then(|e| e.as_array())
    } else {
        v.get("data")
            .and_then(|d| d.get(0))
            .and_then(|d| d.get("embedding"))
            .and_then(|e| e.as_array())
    }
    .ok_or_else(|| {
        if is_multimodal {
            "embedding 响应缺少 data.embedding".to_string()
        } else {
            "embedding 响应缺少 data[0].embedding".to_string()
        }
    })?;

    arr.iter()
        .map(|x| x.as_f64().map(|f| f as f32))
        .collect::<Option<Vec<f32>>>()
        .ok_or_else(|| "embedding 向量元素非数字".to_string())
}
