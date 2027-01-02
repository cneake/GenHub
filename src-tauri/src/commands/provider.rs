// Provider Management, Model Fetching, Usage Stats, Cost, Skill Overlay, Alerts, Window Control
use crate::db::{self, Database};
use crate::usage::{self, ToolUsage};
use tauri::Manager;
use tauri::Emitter;
use serde::{Serialize, Deserialize};
use serde_json;
use reqwest;

// ===== Provider 管理 =====

#[tauri::command]
pub fn get_providers(db: tauri::State<'_, Database>) -> Result<Vec<db::Provider>, String> {
    db.get_providers()
}

#[tauri::command]
pub fn get_provider(id: String, db: tauri::State<'_, Database>) -> Result<Option<db::Provider>, String> {
    db.get_provider(&id)
}

#[tauri::command]
pub fn add_provider(
    id: String,
    name: String,
    base_url: String,
    icon: String,
    category: String,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.add_provider(id, name, base_url, icon, category)
}

#[tauri::command]
pub fn delete_provider(id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_provider(&id)
}

#[tauri::command]
pub fn set_provider_api_key(
    provider_id: String,
    api_key: String,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.set_provider_api_key(&provider_id, &api_key)
}

#[tauri::command]
pub fn set_provider_model(
    provider_id: String,
    model_name: String,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.set_provider_model(&provider_id, &model_name)
}

#[tauri::command]
pub fn set_provider_pricing(
    provider_id: String,
    input_price: Option<f64>,
    output_price: Option<f64>,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.set_provider_pricing(&provider_id, input_price, output_price)
}

#[tauri::command]
pub fn get_provider_default_model(
    provider_id: String,
    db: tauri::State<'_, Database>,
) -> Result<Option<String>, String> {
    Ok(db.get_provider_default_model(&provider_id))
}

/// 从 Provider 的 /v1/models 端点获取模型列表
#[tauri::command]
pub async fn fetch_provider_models(
    provider_id: String,
    db: tauri::State<'_, Database>,
) -> Result<Vec<ModelCapability>, String> {
    let provider = db.get_provider_by_id(&provider_id)?;
    let base_url = provider.base_url.trim_end_matches('/');
    let url = format!("{}/models", base_url);

    let api_key = provider.api_key.ok_or("该 Provider 未配置 API Key")?;

    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !resp.status().is_success() {
        let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API 返回错误: {}", err_text));
    }

    #[derive(serde::Deserialize)]
    struct ModelsResponse {
        data: Vec<ModelInfo>,
    }
    #[derive(serde::Deserialize)]
    struct ModelInfo {
        id: String,
        #[allow(dead_code)]
        name: Option<String>,
    }

    let models: ModelsResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析失败: {}", e))?;

    Ok(models.data.into_iter().map(|m| ModelCapability {
        id: m.id,
        name: m.name,
        function_calling: None,
        context_window: None,
        input_modalities: Vec::new(),
        output_modalities: Vec::new(),
    }).collect())
}

/// 从 Provider 的 /v1/models 端点获取模型列表（直接传入 API Key，不依赖数据库）
#[tauri::command]
pub async fn fetch_provider_models_with_key(
    provider_id: String,
    api_key: String,
    db: tauri::State<'_, Database>,
) -> Result<Vec<String>, String> {
    let provider = db.get_provider_by_id(&provider_id)?;
    let base_url = provider.base_url.trim_end_matches('/');
    let url = format!("{}/models", base_url);
    
    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;
    
    if !resp.status().is_success() {
        let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API 返回错误: {}", err_text));
    }
    
    #[derive(serde::Deserialize)]
    struct ModelsResponse {
        data: Vec<ModelInfo>,
    }
    #[derive(serde::Deserialize)]
    struct ModelInfo {
        id: String,
    }
    
    let models: ModelsResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析失败: {}", e))?;

    Ok(models.data.into_iter().map(|m| m.id).collect())
}

/// 批量拉取所有有 API Key 的 Provider 的模型列表
#[tauri::command]
pub async fn fetch_all_provider_models(
    db: tauri::State<'_, Database>,
) -> Result<Vec<ProviderModelsResult>, String> {
    use std::sync::mpsc;

    let providers = db.get_providers()?;
    let client = reqwest::Client::new();

    // 用 channel 收集结果，避免 Arc<Mutex> 的 Debug 问题
    let (tx, rx) = mpsc::channel();

    let handles: Vec<_> = providers
        .into_iter()
        .filter(|p| p.api_key.as_ref().is_some_and(|k| !k.is_empty()))
        .map(|provider| {
            let client = client.clone();
            let tx = tx.clone();
            let api_key = provider.api_key.clone().expect("filtered provider must have api_key");

            std::thread::spawn(move || {
                let base_url = provider.base_url.trim_end_matches('/');
                let url = format!("{}/models", base_url);
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("failed to build tokio runtime for model fetch");

                let result = rt.block_on(async {
                    let resp = match client
                        .get(&url)
                        .header("Authorization", format!("Bearer {}", api_key))
                        .timeout(std::time::Duration::from_secs(10))
                        .send()
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            return ProviderModelsResult {
                                provider_id: provider.id.clone(),
                                provider_name: provider.name.clone(),
                                success: false,
                                error: Some(format!("网络请求失败: {}", e)),
                                models: Vec::new(),
                            };
                        }
                    };

                    let status = resp.status();
                    if !status.is_success() {
                        let err_text = resp.text().await.unwrap_or_default();
                        return ProviderModelsResult {
                            provider_id: provider.id.clone(),
                            provider_name: provider.name.clone(),
                            success: false,
                            error: Some(format!("API {}: {}", status, err_text)),
                            models: Vec::new(),
                        };
                    }

                    #[derive(serde::Deserialize)]
                    struct ModelsResponse { data: Vec<ModelInfo> }
                    #[derive(serde::Deserialize)]
                    struct ModelInfo { id: String, name: Option<String> }

                    match resp.json::<ModelsResponse>().await {
                        Ok(data) => ProviderModelsResult {
                            provider_id: provider.id.clone(),
                            provider_name: provider.name.clone(),
                            success: true,
                            error: None,
                            models: data.data.into_iter().map(|m| ModelCapability {
                                id: m.id,
                                name: m.name,
                                function_calling: None,
                                context_window: None,
                                input_modalities: Vec::new(),
                                output_modalities: Vec::new(),
                            }).collect(),
                        },
                        Err(e) => ProviderModelsResult {
                            provider_id: provider.id.clone(),
                            provider_name: provider.name.clone(),
                            success: false,
                            error: Some(format!("解析失败: {}", e)),
                            models: Vec::new(),
                        },
                    }
                });
                let _ = tx.send(result);
            })
        })
        .collect();

    drop(tx); // 关闭 sender
    let results: Vec<ProviderModelsResult> = rx.into_iter().collect();

    // 按 sort_order 排序（与 providers 顺序一致）
    // handles 在 drop 前 join
    for h in handles {
        let _ = h.join();
    }

    Ok(results)
}

#[derive(serde::Serialize, Debug)]
pub struct ProviderModelsResult {
    provider_id: String,
    provider_name: String,
    success: bool,
    error: Option<String>,
    models: Vec<ModelCapability>,
}

/// 模型能力信息
#[derive(serde::Serialize, Clone, Debug)]
pub struct ModelCapability {
    id: String,
    /// 模型显示名称（从 API name 字段获取）
    name: Option<String>,
    /// 是否支持 function calling（从 API features.tools.function_calling 推断）
    function_calling: Option<bool>,
    /// 上下文窗口大小
    context_window: Option<u64>,
    /// 输入模态（text/image/audio/video）
    input_modalities: Vec<String>,
    /// 输出模态
    output_modalities: Vec<String>,
}

/// 从 Provider 获取详细模型列表（含能力信息）
/// 豆包 API 返回 features.tools.function_calling，OpenAI 标准 /v1/models 不返回
/// 能解析到则填，无法解析的为 None
#[tauri::command]
pub async fn fetch_provider_models_detailed(
    provider_id: String,
    api_key: String,
    db: tauri::State<'_, Database>,
) -> Result<Vec<ModelCapability>, String> {
    let provider = db.get_provider_by_id(&provider_id)?;
    let base_url = provider.base_url.trim_end_matches('/');
    let url = format!("{}/models", base_url);

    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !resp.status().is_success() {
        let err_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API 返回错误: {}", err_text));
    }

    // 先用 Value 接住，灵活解析豆包/其他 provider
    let raw: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析失败: {}", e))?;

    let data = raw.get("data").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let mut out: Vec<ModelCapability> = Vec::with_capacity(data.len());
    for m in data {
        let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if id.is_empty() { continue; }
        let name = m.get("name").and_then(|v| v.as_str()).map(String::from);

        // 豆包结构: features.tools.function_calling
        let function_calling = m
            .get("features")
            .and_then(|f| f.get("tools"))
            .and_then(|t| t.get("function_calling"))
            .and_then(|v| v.as_bool());

        // 备用：如果 features 不存在，但模型名包含 pro/plus/max 也默认标记 true
        let function_calling = function_calling.or_else(|| {
            let lower = id.to_lowercase();
            if lower.contains("-pro") || lower.contains("-plus") || lower.contains("-max")
                || lower.contains("seed-1.6") || lower.contains("seed-2-1") {
                Some(true)
            } else if lower.contains("-lite") || lower.contains("-mini") {
                Some(false)
            } else {
                None
            }
        });

        let context_window = m
            .get("token_limits")
            .and_then(|t| t.get("context_window"))
            .and_then(|v| v.as_u64());

        let input_modalities = m
            .get("modalities")
            .and_then(|m| m.get("input_modalities"))
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();

        let output_modalities = m
            .get("modalities")
            .and_then(|m| m.get("output_modalities"))
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();

        out.push(ModelCapability {
            id,
            name,
            function_calling,
            context_window,
            input_modalities,
            output_modalities,
        });
    }

    Ok(out)
}


#[tauri::command]
pub fn get_usage_stats(db: tauri::State<'_, Database>) -> Vec<ToolUsage> {
    // 从 token_usage_log 表聚合各工具用量
    let tool_ids = ["claude-code","claude-desktop","codex","gemini-cli","opencode","openclaw","hermes-agent","grok-build","qoder-cli","deepseek-cli"];
    let mut result = Vec::new();
    for tid in &tool_ids {
        let (input, output, total) = db.get_token_usage_by_tool(tid).unwrap_or((0,0,0));
        result.push(ToolUsage {
            tool_id: tid.to_string(),
            tool_name: tid.to_string(),
            supported: total > 0,
            total_sessions: 0,
            total_input_tokens: input as u64,
            total_output_tokens: output as u64,
            total_cache_read_tokens: 0,
            total_cache_creation_tokens: 0,
            daily: vec![],
        });
    }
    result
}

#[tauri::command]
pub fn get_total_usage(db: tauri::State<'_, Database>) -> usage::TotalUsage {
    let tool_ids = ["claude-code","claude-desktop","codex","gemini-cli","opencode","openclaw","hermes-agent","grok-build","qoder-cli","deepseek-cli"];
    let mut total_input = 0u64;
    let mut total_output = 0u64;
    let mut count = 0u64;
    
    for tid in &tool_ids {
        let (input, output, total) = db.get_token_usage_by_tool(tid).unwrap_or((0,0,0));
        if total > 0 {
            total_input += input as u64;
            total_output += output as u64;
            count += 1;
        }
    }
    
    usage::TotalUsage {
        total_input_tokens: total_input,
        total_output_tokens: total_output,
        tool_count: count,
    }
}

#[tauri::command]
pub fn get_daily_usage(db: tauri::State<'_, Database>, tool_id: String, days: Option<u64>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let keep_days = days.unwrap_or(7);
    let rows = db.get_daily_token_usage(&tool_id, keep_days)?;
    // Return as array of [date, input_tokens, output_tokens]
    Ok(rows.into_iter().map(|(date, inp, out)| {
        vec![
            serde_json::Value::String(date),
            serde_json::Value::Number(serde_json::Number::from(inp)),
            serde_json::Value::Number(serde_json::Number::from(out)),
        ]
    }).collect())
}

/// 返回各工具的模型级用量明细（前端据此算费用）
#[derive(Serialize)]
pub struct ModelBreakdown {
    tool_id: String,
    model: String,
    input_tokens: u64,
    output_tokens: u64,
}

#[tauri::command]
pub fn get_cost_breakdown(db: tauri::State<'_, Database>) -> Vec<ModelBreakdown> {
    let tool_ids = ["claude-code","claude-desktop","codex","gemini-cli","opencode","openclaw","hermes-agent","grok-build","qoder-cli","deepseek-cli"];
    let mut result = Vec::new();
    for tid in &tool_ids {
        if let Ok(rows) = db.get_model_breakdown(tid) {
            for (model, inp, out) in rows {
                result.push(ModelBreakdown {
                    tool_id: tid.to_string(),
                    model,
                    input_tokens: inp as u64,
                    output_tokens: out as u64,
                });
            }
        }
    }
    result
}

#[tauri::command]
pub fn toggle_skill_overlay(app: tauri::AppHandle) -> Result<(), String> {
    
    if let Some(window) = app.get_webview_window("skill-overlay") {
        let visible = window.is_visible().map_err(|e| e.to_string())?;
        if visible {
            window.hide().map_err(|e| e.to_string())?;
        } else {
            window.show().map_err(|e| e.to_string())?;
            window.set_focus().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    
    // 创建新窗口
    let _window = tauri::webview::WebviewWindowBuilder::new(
        &app,
        "skill-overlay",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .initialization_script("window.__IS_SKILL_OVERLAY__ = true;")
    .title("技能调用")
    .inner_size(300.0, 500.0)
    .min_inner_size(240.0, 300.0)
    .decorations(false)
    .always_on_top(true)
    .resizable(true)
    .skip_taskbar(true)
    .background_color(tauri::webview::Color(18, 18, 30, 255))
    .build()
    .map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
pub fn log_skill_invoke(app: tauri::AppHandle, db: tauri::State<'_, Database>, tool_id: String, skill_slug: String, skill_name: String) -> Result<i64, String> {
    // 先插入/检查去重
    let id = match db.log_skill_invoke_dedup(&tool_id, &skill_slug, &skill_name, 5) {
        Ok(id) => id,
        Err(e) => return Err(format!("DB insert failed: {}", e)),
    };
    // 无论是否是重复调用，都要 emit skill-invoked 事件（触发前端高亮和通知）
    let created_at = if id > 0 {
        // 新插入：清理历史重复，获取真实时间
        let _ = db.dedup_skill_invoke_log_all();
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
    } else {
        // 重复调用：构造时间（前端不依赖此时间做高亮判断）
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
    };
    let payload = serde_json::json!({
        "id": id,
        "tool_id": tool_id.clone(),
        "skill_slug": skill_slug.clone(),
        "skill_name": skill_name.clone(),
        "created_at": created_at,
    });
    // DEBUG: emit 前写日志
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{}\\codexhub_skill_invoke_debug.log", std::env::temp_dir().display()))
        .map(|mut f| {
            use std::io::Write;
            let _ = writeln!(f, "[{}] about to emit skill-invoked, payload={}", chrono::Local::now().format("%H:%M:%S%.3f"), payload);
        });
    let emit_result = app.emit("skill-invoked", payload);
    // DEBUG: emit 后写日志
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{}\\codexhub_skill_invoke_debug.log", std::env::temp_dir().display()))
        .map(|mut f| {
            use std::io::Write;
            let _ = writeln!(f, "[{}] emit result: {:?}", chrono::Local::now().format("%H:%M:%S%.3f"), emit_result);
        });
    // NOTE: 不再创建独立 overlay 窗口，由前端 ChatMain 监听 skill-invoked 事件在聊天区内部渲染通知
    Ok(id)
}



#[tauri::command]
pub fn get_recent_skill_invokes(db: tauri::State<'_, Database>, limit: Option<u32>) -> Result<Vec<serde_json::Value>, String> {
    let rows = db.get_recent_skill_invokes(limit.unwrap_or(50))?;
    Ok(rows.into_iter().map(|(id, tool_id, slug, name, ts)| {
        serde_json::json!({
            "id": id,
            "tool_id": tool_id,
            "skill_slug": slug,
            "skill_name": name,
            "created_at": ts,
        })
    }).collect())
}

#[tauri::command]
pub fn dedup_skill_invoke_log(db: tauri::State<'_, Database>, window_secs: Option<i64>) -> Result<usize, String> {
    db.dedup_skill_invoke_log(window_secs.unwrap_or(5))
}

#[tauri::command]
pub fn dedup_skill_invoke_log_all(db: tauri::State<'_, Database>) -> Result<usize, String> {
    db.dedup_skill_invoke_log_all()
}

#[tauri::command]
pub fn get_main_window_rect(app: tauri::AppHandle) -> Option<serde_json::Value> {
    app.get_webview_window("main").and_then(|w| {
        let pos = w.outer_position().ok()?;
        let size = w.outer_size().ok()?;
        let x = pos.x as f64;
        let y = pos.y as f64;
        let width = size.width as f64;
        let height = size.height as f64;
        log::debug!("[get_main_window_rect] x={} y={} w={} h={}", x, y, width, height);
        Some(serde_json::json!({
            "x": x,
            "y": y,
            "width": width,
            "height": height
        }))
    })
}

// ===== 用量告警 =====

#[tauri::command]
pub fn get_usage_alerts(db: tauri::State<'_, Database>) -> Result<Vec<db::UsageAlert>, String> {
    // UsageAlert is in db module, accessible as db::UsageAlert
    db.get_usage_alerts()
}

#[tauri::command]
pub fn save_usage_alert(
    tool_id: String,
    threshold_percent: i32,
    monthly_limit_tokens: i64,
    enabled: bool,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    db.save_usage_alert(&tool_id, threshold_percent, monthly_limit_tokens, enabled)
}

#[tauri::command]
pub fn delete_usage_alert(tool_id: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.delete_usage_alert(&tool_id)
}

#[tauri::command]
pub fn exit_app(app: tauri::AppHandle) {
    log::info!("[exit_app] invoked, calling app.exit(0)");
    app.exit(0);
}

/// WordPress page HTML parsing and version detection
#[tauri::command]
pub fn hide_to_tray(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|e| e.to_string())
    } else {
        Err("Window not found".to_string())
    }
}

/// 将窗口带到前台
#[tauri::command]
pub fn bring_window_to_front(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        // 检查并聚焦窗口
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        window.set_always_on_top(false).map_err(|e| e.to_string())?;
        Ok(())
    } else {
        Err("Window not found".to_string())
    }
}

/// 最大化窗口
#[tauri::command]
pub fn maximize_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.maximize().map_err(|e| e.to_string())
    } else {
        Err("Window not found".to_string())
    }
}

/// 取消最大化窗口
#[tauri::command]
pub fn unmaximize_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        Err("Window not found".to_string())
    }
}

/// 检查窗口是否最大化
#[tauri::command]
pub fn is_window_maximized(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(window) = app.get_webview_window("main") {
        window.is_maximized().map_err(|e| e.to_string())
    } else {
        Err("Window not found".to_string())
    }
}


// ===== 免费额度巡检与自动优先级切换 =====
const FREE_PREFIX: &str = "free-";

const KEY_FREE_PRIORITY: &str = "free_quota_priority";
const KEY_FREE_FALLBACK: &str = "free_quota_fallback_map";

const NO_KEY_WORDS: [&str; 9] = [
    "ovhcloud", "kilo", "llm7", "derouter", "no key", "no api key", "no signup", "anonymous", "no account",
];

fn is_usable_free(p: &db::Provider) -> bool {
    if !p.id.starts_with(FREE_PREFIX) {
        return false;
    }
    let has_key = p.api_key.as_deref().map(|k| !k.trim().is_empty()).unwrap_or(false);
    if has_key {
        return true;
    }
    let blob = format!("{} {} {}", p.name, p.base_url, p.category).to_lowercase();
    NO_KEY_WORDS.iter().any(|w| blob.contains(w))
}

#[derive(Serialize)]
pub struct FreeCheckItem {
    pub id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Serialize)]
pub struct FreeCheckResult {
    pub checked: usize,
    pub alive: Vec<String>,
    pub removed: Vec<FreeCheckItem>,
    pub active_free_id: Option<String>,
}

async fn probe_free_provider(p: &db::Provider) -> Result<(), String> {
    if p.base_url.contains('{') {
        return Ok(()); // 含占位符的端点跳过探测，避免误判
    }
    let base = p.base_url.trim_end_matches('/');
    let client = reqwest::Client::new();
    let timeout = std::time::Duration::from_secs(8);
    if let Some(key) = p.api_key.as_deref()
        .filter(|s| !s.trim().is_empty() && !db::is_no_key_token(s))
    {
        let resp = client
            .get(format!("{}/models", base))
            .header("Authorization", format!("Bearer {}", key))
            .timeout(timeout)
            .send()
            .await
            .map_err(|e| format!("网络失败: {}", e))?;
        let st = resp.status();
        if !st.is_success() {
            return Err(format!("HTTP {}", st.as_u16()));
        }
        return Ok(());
    }
    let body = serde_json::json!({
        "model": "auto",
        "messages": [{"role": "user", "content": "hi"}],
        "max_tokens": 1
    });
    let resp = client
        .post(format!("{}/chat/completions", base))
        .json(&body)
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| format!("网络失败: {}", e))?;
    let st = resp.status();
    if !st.is_success() {
        return Err(format!("HTTP {}", st.as_u16()));
    }
    Ok(())
}

fn free_priority_enabled(db: &Database) -> bool {
    db.get_setting(KEY_FREE_PRIORITY)
        .ok()
        .flatten()
        .as_deref()
        == Some("1")
}

fn apply_free_priority(enabled: bool, db: &Database, alive: Option<&[String]>) -> Result<String, String> {
    let tools = db.get_cli_tools()?;
    let all = db.get_providers()?;
    if enabled {
        // 存量免 Key Provider 若未写入占位令牌，补齐后再激活，避免触发"未配置 API Key"
        for p in &all {
            if is_usable_free(p) && p.api_key.as_deref().map(|k| k.trim().is_empty()).unwrap_or(true) {
                let _ = db.set_provider_api_key(&p.id, db::NO_KEY_TOKEN);
            }
        }
        let all = db.get_providers()?;
        let mut fallback = serde_json::Map::new();
        for t in &tools {
            if let Some(pid) = &t.active_provider_id {
                if !pid.starts_with(FREE_PREFIX) {
                    fallback.insert(t.id.clone(), serde_json::Value::String(pid.clone()));
                }
            }
        }
        if !fallback.is_empty() {
            db.set_setting(KEY_FREE_FALLBACK, &serde_json::Value::Object(fallback).to_string())?;
        }
        let cand: Vec<&db::Provider> = all
            .iter()
            .filter(|p| is_usable_free(p)
                && alive.map(|a| a.contains(&p.id)).unwrap_or(true))
            .collect();
        let chosen = cand
            .iter()
            .find(|p| p.api_key.as_deref().map(|k| !k.trim().is_empty()).unwrap_or(false))
            .or_else(|| cand.first());
        if let Some(c) = chosen {
            // 免费 Provider 被清理过 tool_provider_configs 时自动补回默认模型
            if let Some(model) = db::default_model_for_free(c) {
                let _ = db.set_provider_model(&c.id, &model);
            }
            let mut n = 0usize;
            for t in &tools {
                if db.activate_provider_for_tool(&t.id, &c.id).is_ok() {
                    n += 1;
                }
            }
            db.set_setting(KEY_FREE_PRIORITY, "1")?;
            Ok(format!("已启用免费额度优先：{}（{} 个工具）", c.name, n))
        } else {
            // 无可用免费额度，自动切回一键配置
            let _ = apply_free_priority(false, db, None);
            Ok("暂无可用免费额度，已自动切回一键配置".to_string())
        }
    } else {
        let fallback: std::collections::HashMap<String, String> = db
            .get_setting(KEY_FREE_FALLBACK)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let default_non_free = all
            .iter()
            .find(|p| !p.id.starts_with(FREE_PREFIX))
            .map(|p| p.id.clone());
        let mut n = 0usize;
        for t in &tools {
            let target = fallback
                .get(&t.id)
                .cloned()
                .or_else(|| default_non_free.clone());
            if let Some(pid) = target {
                if all.iter().any(|p| p.id == pid)
                    && db.activate_provider_for_tool(&t.id, &pid).is_ok()
                {
                    n += 1;
                }
            }
        }
        db.set_setting(KEY_FREE_PRIORITY, "0")?;
        Ok(format!("已关闭免费额度优先，恢复自有 Key（{} 个工具）", n))
    }
}

const KEY_FREE_BOOTSTRAP: &str = "free_quota_bootstrap_done";
const FREE_APIS_JSON: &str = include_str!("../../../src/data/free-llm-apis.json");

#[derive(Deserialize)]
struct FreeApiEntry {
    name: String,
    description: Option<String>,
    #[serde(rename = "baseUrl")]
    base_url: String,
    models: Option<Vec<serde_json::Value>>,
}

#[derive(Deserialize)]
struct FreeApiData {
    providers: Vec<FreeApiEntry>,
}

#[derive(Serialize)]
pub struct FreeBootstrapResult {
    pub checked: usize,
    pub usable: Vec<String>,
    pub activated: Option<String>,
    pub removed: Vec<String>,
}

fn slug_of(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn first_model_of(e: &FreeApiEntry) -> Option<String> {
    e.models.as_ref()?.first()
        .and_then(|m| m.get("id").or_else(|| m.get("name")))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

async fn probe_candidate(base_url: &str, model: &str) -> Result<(), String> {
    let base = base_url.trim().trim_end_matches('/');
    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": "hi"}],
        "max_tokens": 1
    });
    let resp = client
        .post(format!("{}/chat/completions", base))
        .json(&body)
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("网络失败: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| format!("解析失败: {}", e))?;
    if v.get("choices").and_then(|c| c.as_array()).map(|a| !a.is_empty()).unwrap_or(false) {
        Ok(())
    } else {
        Err("响应无有效 choices".to_string())
    }
}

/// 首次启动自检：探活内置免 Key 免费 Provider，只填入并启用实测可用者
#[tauri::command]
pub async fn bootstrap_free_quota(
    db: tauri::State<'_, Database>,
) -> Result<FreeBootstrapResult, String> {
    if db.get_setting(KEY_FREE_BOOTSTRAP).ok().flatten().as_deref() == Some("1") {
        return Ok(FreeBootstrapResult { checked: 0, usable: vec![], activated: None, removed: vec![] });
    }
    let data: FreeApiData = serde_json::from_str(FREE_APIS_JSON).map_err(|e| e.to_string())?;
    let nokey: Vec<&FreeApiEntry> = data.providers.iter().filter(|p| {
        let blob = format!("{} {} {}", p.name, p.description.as_deref().unwrap_or(""), p.base_url).to_lowercase();
        NO_KEY_WORDS.iter().any(|w| blob.contains(w))
    }).collect();

    let mut usable: Vec<(String, String, String, String)> = Vec::new();
    let mut removed = Vec::new();
    for e in &nokey {
        let Some(model) = first_model_of(e) else { continue; };
        let id = format!("free-{}", slug_of(&e.name));
        if probe_candidate(&e.base_url, &model).await.is_ok() {
            usable.push((id, e.name.clone(), e.base_url.clone(), model));
        } else if db.get_provider_by_id(&id).is_ok() {
            let _ = db.delete_provider(&id);
            removed.push(e.name.clone());
        }
    }

    for (id, name, base, model) in &usable {
        let _ = db.add_provider(id.clone(), name.clone(), base.clone(), "🆓".into(), "overseas".into());
        let empty_key = db.get_provider_by_id(id).ok()
            .and_then(|p| p.api_key)
            .map(|k| k.trim().is_empty())
            .unwrap_or(true);
        if empty_key {
            let _ = db.set_provider_api_key(id, db::NO_KEY_TOKEN);
        }
        let _ = db.set_provider_model(id, model);
    }

    let alive: Vec<String> = usable.iter().map(|x| x.0.clone()).collect();
    if !alive.is_empty() {
        let _ = apply_free_priority(true, &db, Some(&alive));
    }
    let activated = db.get_cli_tools().ok().and_then(|ts| ts.first().and_then(|t| t.active_provider_id.clone()))
        .filter(|id| id.starts_with(FREE_PREFIX));
    let _ = db.set_setting(KEY_FREE_BOOTSTRAP, "1");
    Ok(FreeBootstrapResult {
        checked: nokey.len(),
        usable: alive,
        activated,
        removed,
    })
}

#[tauri::command]
pub fn get_free_quota_priority(db: tauri::State<'_, Database>) -> Result<bool, String> {
    Ok(free_priority_enabled(&db))
}

#[tauri::command]
pub fn set_free_quota_priority(
    enabled: bool,
    db: tauri::State<'_, Database>,
) -> Result<String, String> {
    apply_free_priority(enabled, &db, None)
}

/// 巡检所有免费 Provider：明确 4xx 失效的自动删除；免费全失效时自动切回一键配置
#[tauri::command]
pub async fn check_free_providers(
    db: tauri::State<'_, Database>,
) -> Result<FreeCheckResult, String> {
    let all = db.get_providers()?;
    let free: Vec<db::Provider> = all
        .into_iter()
        .filter(|p| p.id.starts_with(FREE_PREFIX))
        .collect();
    let mut alive = Vec::new();
    let mut removed = Vec::new();
    for p in &free {
        if !is_usable_free(p) {
            continue; // 未填 Key 的厂商只是未配置，不判失效、不删除
        }
        match probe_free_provider(p).await {
            Ok(()) => alive.push(p.id.clone()),
            Err(e) => {
                let code = e.strip_prefix("HTTP ").and_then(|s| s.parse::<u16>().ok());
                if let Some(c) = code {
                    if (400..500).contains(&c) {
                        db.delete_provider(&p.id)?;
                        removed.push(FreeCheckItem {
                            id: p.id.clone(),
                            name: p.name.clone(),
                            reason: e.clone(),
                        });
                        continue;
                    }
                }
                alive.push(p.id.clone()); // 网络/超时不误删
            }
        }
    }
    let mut active_free_id = None;
    if free_priority_enabled(&db) {
        let _ = apply_free_priority(true, &db, Some(&alive));
        active_free_id = db
            .get_cli_tools()?
            .first()
            .and_then(|t| t.active_provider_id.clone())
            .filter(|id| id.starts_with(FREE_PREFIX));
    }
    Ok(FreeCheckResult {
        checked: free.iter().filter(|p| is_usable_free(p)).count(),
        alive,
        removed,
        active_free_id,
    })
}
