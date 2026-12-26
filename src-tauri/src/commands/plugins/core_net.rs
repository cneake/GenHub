//! core_net 插件：联网类内置工具的实体实现（web_search / web_fetch）。
//!
//! 复用 `harness_tools` 的 `pub(crate)` 共享 helper：搜索防循环（会话计数 + 缓存）、
//! Bing 结果解析、HTML 剥离、SSRF 字面 + DNS 级防护、输出截断。行为与原分支完全一致。

use crate::commands::harness_tools::{
    is_private_host, parse_bing_results, search_cache_key, strip_html, SEARCH_CACHE,
    SEARCH_CACHE_MAX, SEARCH_COUNT, SEARCH_COUNT_MAX, WEB_FETCH_MAX_BYTES, WEB_FETCH_MAX_CHARS,
    WEB_SEARCH_MAX_RESULTS,
};
use crate::db::Database;
use serde_json::Value;
use tauri::Window;

pub(crate) async fn web_search(
    _window: &Window,
    _db: &Database,
    args: &Value,
) -> String {
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim();
    if query.is_empty() {
        return "query 不能为空。".to_string();
    }
    // 防循环熔断 1：重复查询直接复用缓存，阻止弱模型反复搜同一内容
    let key = search_cache_key(query);
    if let Ok(cache) = SEARCH_CACHE.lock() {
        if let Some((_, cached)) = cache.iter().rev().find(|(k, _)| *k == key) {
            return format!(
                "（该查询此前已搜索过，直接复用缓存结果——请基于结果回答，不要用相似关键词重复搜索）\n{}",
                cached
            );
        }
    }
    // 防循环熔断 2：会话内搜索次数上限，超出后强制停止
    let used = SEARCH_COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if used > SEARCH_COUNT_MAX {
        return format!(
            "已达到本次会话搜索次数上限（{} 次）。请基于已有结果回答；本地代码/文件问题请改用 find_files/grep_files/read_file；确需继续搜索请重启应用。",
            SEARCH_COUNT_MAX
        );
    }
    let url = format!("https://cn.bing.com/search?q={}", urlencoding::encode(query));
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
    {
        Ok(c) => c,
        Err(e) => return format!("构造 HTTP 客户端失败: {}", e),
    };
    let body = match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.text().await {
            Ok(t) => t,
            Err(e) => return format!("读取搜索结果失败: {}", e),
        },
        Ok(resp) => return format!("搜索请求返回 HTTP {}", resp.status()),
        Err(e) => return format!("搜索请求失败: {}", e),
    };
    let result = parse_bing_results(&body, WEB_SEARCH_MAX_RESULTS);
    if let Ok(mut cache) = SEARCH_CACHE.lock() {
        if cache.len() >= SEARCH_CACHE_MAX {
            cache.pop_front();
        }
        cache.push_back((key, result.clone()));
    }
    result
}

pub(crate) async fn web_fetch(
    _window: &Window,
    _db: &Database,
    args: &Value,
) -> String {
    let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if url.is_empty() {
        return "url 不能为空。".to_string();
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return "仅支持 http/https 链接。".to_string();
    }
    // 防 SSRF：拒绝内网/本地地址（域名级，DNS 级防护见 is_private_host 注释）
    let host_start = url.find("://").map(|i| i + 3).unwrap_or(0);
    let host = url[host_start..].split(['/', ':', '?']).next().unwrap_or("").trim();
    if host.is_empty() || is_private_host(host) {
        return "已拒绝访问内网/本地地址（SSRF 防护）。".to_string();
    }
    // P1e: DNS 级 SSRF 防护——域名可能解析到内网（如 localhost.me 类、CNAME 指内网），
    // 解析后逐个校验解析出的 IP，命中内网/环回/链路本地即拒绝。
    if !host.contains(':') && !host.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        if let Ok(iter) = tokio::net::lookup_host((host, 80)).await {
            for addr in iter {
                let ip = addr.ip();
                let internal = match ip {
                    std::net::IpAddr::V4(v4) => {
                        v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
                    }
                    std::net::IpAddr::V6(v6) => {
                        v6.is_loopback() || v6.is_unspecified()
                    }
                };
                if internal {
                    log::warn!("[harness] SSRF blocked: {} resolves to internal IP {}", host, ip);
                    return format!("已拒绝访问 {}（SSRF DNS 防护：解析到内网地址 {}）。", host, ip);
                }
            }
        }
    }
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
    {
        Ok(c) => c,
        Err(e) => return format!("构造 HTTP 客户端失败: {}", e),
    };
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(e) => return format!("请求失败: {}", e),
    };
    let status = resp.status();
    let bytes = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => return format!("读取响应失败: {}", e),
    };
    if bytes.len() as u64 > WEB_FETCH_MAX_BYTES {
        return format!("页面过大（{} 字节，上限 {}），已拒绝抓取。", bytes.len(), WEB_FETCH_MAX_BYTES);
    }
    let raw = String::from_utf8_lossy(&bytes).to_string();
    let clean = strip_html(&raw);
    let body = if clean.chars().count() > WEB_FETCH_MAX_CHARS {
        let cut: String = clean.chars().take(WEB_FETCH_MAX_CHARS).collect();
        format!("{}...\n\n[内容过长，已截断，原文 {} 字符]", cut, clean.chars().count())
    } else {
        clean
    };
    format!("[HTTP {}] {}\n{}", status, url, body)
}
