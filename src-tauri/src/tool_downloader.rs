use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::Emitter;

/// 取消标志：当前只支持一个并发的工具安装/升级操作（前端弹窗保证）。
static CANCEL_FLAG: AtomicBool = AtomicBool::new(false);

pub fn reset_cancel() {
    CANCEL_FLAG.store(false, Ordering::SeqCst);
}

pub fn request_cancel() {
    CANCEL_FLAG.store(true, Ordering::SeqCst);
}

pub fn is_cancelled() -> bool {
    CANCEL_FLAG.load(Ordering::SeqCst)
}

/// 工具安装进度事件（给前端用）
#[derive(Debug, Clone, Serialize)]
pub struct ToolInstallProgress {
    pub tool_id: String,
    pub step: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>, // 0-100
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_mbps: Option<f64>,
}

impl ToolInstallProgress {
    pub fn emit(&self, window: Option<&tauri::Window>) {
        if let Some(w) = window {
            let _ = w.emit("tool_install_progress", self);
        }
    }

    pub fn simple(tool_id: &str, step: &str, message: &str) -> Self {
        Self {
            tool_id: tool_id.to_string(),
            step: step.to_string(),
            message: message.to_string(),
            progress: None,
            bytes: None,
            total_bytes: None,
            speed_mbps: None,
        }
    }

    pub fn progress(
        tool_id: &str,
        step: &str,
        message: &str,
        bytes: u64,
        total_bytes: u64,
        speed_mbps: f64,
    ) -> Self {
        let pct = if total_bytes > 0 {
            (bytes as f64 / total_bytes as f64 * 100.0).min(99.9)
        } else {
            0.0
        };
        Self {
            tool_id: tool_id.to_string(),
            step: step.to_string(),
            message: message.to_string(),
            progress: Some(pct),
            bytes: Some(bytes),
            total_bytes: Some(total_bytes),
            speed_mbps: Some(speed_mbps),
        }
    }
}

/// 工具包清单
#[derive(Debug, Clone, Deserialize)]
pub struct BundleManifest {
    #[serde(default)]
    pub base_url: String,
    pub bundles: Vec<BundleEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BundleEntry {
    pub tool_id: String,
    pub version: String,
    pub platform: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

fn current_platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn default_manifest_url() -> String {
    std::env::var("GENHUB_TOOL_BUNDLE_URL")
        .unwrap_or_else(|_| "https://agent.eake.cn/wp-content/genhub-tool-bundles/manifest.json".to_string())
}

pub async fn fetch_manifest() -> Result<BundleManifest, String> {
    let url = default_manifest_url();
    // 本地测试支持：file:// 清单直接从磁盘读取，无需 HTTP 服务器
    if url.starts_with("file://") {
        let path = url.trim_start_matches("file://").trim_start_matches('/').to_string();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("读取本地清单失败 {}: {}", path, e))?;
        let manifest: BundleManifest = serde_json::from_str(&text)
            .map_err(|e| format!("解析本地清单失败: {}", e))?;
        return Ok(manifest);
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {}", e))?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("获取工具包清单失败: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("工具包清单返回 HTTP {}", resp.status()));
    }
    let manifest: BundleManifest = resp
        .json()
        .await
        .map_err(|e| format!("解析工具包清单失败: {}", e))?;
    Ok(manifest)
}

/// 在清单中查找匹配的工具包。如果 URL 是相对路径，用 base_url 补全。
pub fn find_bundle(manifest: &BundleManifest, tool_id: &str, version: &str) -> Option<BundleEntry> {
    let platform = current_platform();
    let mut entry = manifest.bundles.iter().find(|b| {
        b.tool_id == tool_id && b.version == version && b.platform == platform
    })?.clone();
    if !entry.url.starts_with("http://") && !entry.url.starts_with("https://") {
        let base = if manifest.base_url.ends_with('/') {
            manifest.base_url.clone()
        } else {
            format!("{}/", manifest.base_url)
        };
        entry.url = format!("{}{}", base, entry.url);
    }
    Some(entry)
}

/// 在清单中查找匹配工具+平台的预构建包版本（不指定具体版本）。
/// 用于「不依赖 npm registry 联网」就能确定该装哪个版本——
/// 预构建包是自包含的，版本本就该由 manifest 决定，不该被 npm 源卡脖子。
pub fn find_bundle_version(manifest: &BundleManifest, tool_id: &str) -> Option<String> {
    let platform = current_platform();
    manifest
        .bundles
        .iter()
        .find(|b| b.tool_id == tool_id && b.platform == platform)
        .map(|b| b.version.clone())
}

/// 下载文件到临时路径，实时 emit 进度，支持取消。
async fn download_with_progress(
    tool_id: &str,
    url: &str,
    dest: &Path,
    expected_size: u64,
    window: Option<&tauri::Window>,
) -> Result<u64, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| format!("创建下载客户端失败: {}", e))?;

    // 本地测试支持：file:// 直接从磁盘拷贝，真实进度、无需 HTTP 服务器
    if url.starts_with("file://") {
        let local = url.trim_start_matches("file://").trim_start_matches('/').to_string();
        return copy_local_file_with_progress(tool_id, &local, dest, expected_size, window).await;
    }

    ToolInstallProgress::simple(tool_id, "downloading", &format!("正在连接 {}...", url))
        .emit(window);

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载失败: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("下载返回 HTTP {}", resp.status()));
    }

    let total = resp
        .content_length()
        .unwrap_or(expected_size);

    let mut stream = resp.bytes_stream();
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("创建临时文件失败: {}", e))?;

    let mut downloaded: u64 = 0;
    let start = Instant::now();
    let mut last_emit = Instant::now();

    while let Some(chunk_result) = stream.next().await {
        if is_cancelled() {
            let _ = std::fs::remove_file(dest);
            return Err("已取消".to_string());
        }
        let chunk = chunk_result.map_err(|e| format!("下载流错误: {}", e))?;
        file.write_all(&chunk).map_err(|e| format!("写入文件失败: {}", e))?;
        downloaded += chunk.len() as u64;

        let now = Instant::now();
        if now.duration_since(last_emit).as_millis() >= 200 {
            let elapsed = now.duration_since(start).as_secs_f64().max(0.001);
            let speed = downloaded as f64 / elapsed / 1_000_000.0;
            let msg = format!(
                "已下载 {:.2} MB / {:.2} MB ({:.2} MB/s)",
                downloaded as f64 / 1_000_000.0,
                total as f64 / 1_000_000.0,
                speed
            );
            ToolInstallProgress::progress(tool_id, "downloading", &msg, downloaded, total, speed).emit(window);
            last_emit = now;
        }
    }

    file.flush().map_err(|e| format!("刷新文件失败: {}", e))?;
    drop(file);

    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let speed = downloaded as f64 / elapsed / 1_000_000.0;
    ToolInstallProgress::progress(tool_id, "downloading", "下载完成，准备校验...", downloaded, total, speed).emit(window);

    Ok(downloaded)
}

/// 本地文件拷贝（file:// 方案）：真实进度、可取消，不需要 HTTP 服务器。
async fn copy_local_file_with_progress(
    tool_id: &str,
    src: &str,
    dest: &Path,
    expected_size: u64,
    window: Option<&tauri::Window>,
) -> Result<u64, String> {
    ToolInstallProgress::simple(tool_id, "downloading", &format!("正在读取本地文件 {}...", src))
        .emit(window);
    let meta = std::fs::metadata(src)
        .map_err(|e| format!("读取本地文件失败 {}: {}", src, e))?;
    let total = if meta.len() > 0 { meta.len() } else { expected_size };
    let mut src_f = std::fs::File::open(src)
        .map_err(|e| format!("打开本地文件失败: {}", e))?;
    let mut dst_f = std::fs::File::create(dest)
        .map_err(|e| format!("创建临时文件失败: {}", e))?;
    let mut buf = [0u8; 256 * 1024];
    let mut downloaded: u64 = 0;
    let start = Instant::now();
    let mut last_emit = Instant::now();
    loop {
        if is_cancelled() {
            let _ = std::fs::remove_file(dest);
            return Err("已取消".to_string());
        }
        let n = src_f.read(&mut buf).map_err(|e| format!("读取文件失败: {}", e))?;
        if n == 0 { break; }
        dst_f.write_all(&buf[..n]).map_err(|e| format!("写入文件失败: {}", e))?;
        downloaded += n as u64;
        let now = Instant::now();
        if now.duration_since(last_emit).as_millis() >= 200 {
            let elapsed = now.duration_since(start).as_secs_f64().max(0.001);
            let speed = downloaded as f64 / elapsed / 1_000_000.0;
            let msg = format!(
                "已复制 {:.2} MB / {:.2} MB ({:.2} MB/s)",
                downloaded as f64 / 1_000_000.0,
                total as f64 / 1_000_000.0,
                speed
            );
            ToolInstallProgress::progress(tool_id, "downloading", &msg, downloaded, total, speed).emit(window);
            last_emit = now;
        }
    }
    dst_f.flush().map_err(|e| format!("刷新文件失败: {}", e))?;
    drop(dst_f);
    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let speed = downloaded as f64 / elapsed / 1_000_000.0;
    ToolInstallProgress::progress(tool_id, "downloading", "读取完成，准备校验...", downloaded, total, speed).emit(window);
    Ok(downloaded)
}

fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path).map_err(|e| format!("打开文件失败: {}", e))?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("读取文件失败: {}", e))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        return Err(format!("SHA256 校验失败: 期望 {} 实际 {}", expected, actual));
    }
    Ok(())
}

/// 解压 zip 到目标目录，emit 粗略进度。
fn extract_zip_with_progress(
    tool_id: &str,
    archive: &Path,
    dest: &Path,
    window: Option<&tauri::Window>,
) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("创建解压目录失败: {}", e))?;

    let file = std::fs::File::open(archive).map_err(|e| format!("打开压缩包失败: {}", e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("读取压缩包失败: {}", e))?;
    let total = zip.len();

    ToolInstallProgress::simple(tool_id, "extracting", &format!("正在解压 {} 个文件...", total)).emit(window);

    for i in 0..total {
        if is_cancelled() {
            return Err("已取消".to_string());
        }
        let mut entry = zip.by_index(i).map_err(|e| format!("读取压缩包条目失败: {}", e))?;
        let out_path = dest.join(entry.mangled_name());
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| format!("创建目录失败: {}", e))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}", e))?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| format!("创建文件失败: {}", e))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| format!("解压文件失败: {}", e))?;
        }
        if i % 100 == 0 || i == total - 1 {
            let pct = ((i + 1) as f64 / total as f64 * 100.0).min(99.9);
            let _ = window.map(|w| {
                let _ = w.emit("tool_install_progress", serde_json::json!({
                    "tool_id": tool_id,
                    "step": "extracting",
                    "message": format!("正在解压... {:.1}%", pct),
                    "progress": pct,
                }));
            });
        }
    }
    Ok(())
}

/// 把旧的包目录挪到 .old-<ts>，失败不抛错。
fn move_package_dir_aside(prefix: &Path, pkg: &str) -> Option<PathBuf> {
    let pkg_dir = prefix.join("node_modules").join(pkg);
    if !pkg_dir.exists() {
        return None;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let old_dir = prefix.join("node_modules").join(format!("{}.old-{}", pkg, ts));
    match std::fs::rename(&pkg_dir, &old_dir) {
        Ok(_) => Some(old_dir),
        Err(_) => None,
    }
}

/// 清理旧的 .old-* 目录（best effort）
fn cleanup_old_dirs(prefix: &Path, pkg: &str) {
    let node_modules = prefix.join("node_modules");
    let prefix_old = format!("{}.old-", pkg);
    let _ = (|| -> std::io::Result<()> {
        for entry in std::fs::read_dir(&node_modules)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix_old) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        Ok(())
    })();
}

/// 尝试从预构建包安装/升级工具。
/// - 返回 Ok(true)：包安装成功。
/// - 返回 Err：清单中无匹配包（含原因），调用方应回退到 npm。
/// - 返回 Err：下载/校验/解压失败。
pub async fn install_tool_from_bundle(
    tool_id: &str,
    target_version: &str,
    prefix: &Path,
    pkg: &str,
    window: Option<&tauri::Window>,
) -> Result<(), String> {
    reset_cancel();

    let manifest = match fetch_manifest().await {
        Ok(m) => m,
        Err(e) => {
            log::warn!("[tool_downloader] 获取清单失败: {}", e);
            ToolInstallProgress::simple(
                tool_id,
                "manifest_error",
                &format!("读取清单失败: {}", e),
            )
            .emit(window);
            return Err(format!("读取清单失败: {}", e));
        }
    };

    let bundle = match find_bundle(&manifest, tool_id, target_version) {
        Some(b) => b,
        None => {
            let plat = current_platform();
            log::info!(
                "[tool_downloader] 未找到 {} v{} (当前平台 {}) 的预构建包，回退 npm",
                tool_id, target_version, plat
            );
            ToolInstallProgress::simple(
                tool_id,
                "bundle_missing",
                &format!(
                    "清单里没有 {} v{} (平台 {}) 的预构建包",
                    tool_id, target_version, plat
                ),
            )
            .emit(window);
            return Err(format!("清单里没有 {} v{} (平台 {}) 的预构建包", tool_id, target_version, plat));
        }
    };

    log::info!(
        "[tool_downloader] 找到包: {} v{} -> {} ({} bytes)",
        tool_id, target_version, bundle.url, bundle.size
    );

    ToolInstallProgress::simple(tool_id, "manifest", &format!("发现预构建包 {} v{}", pkg, target_version))
        .emit(window);

    let temp_dir = std::env::temp_dir().join(format!("genhub-tool-{}-{}", pkg, std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).map_err(|e| format!("创建临时目录失败: {}", e))?;

    let archive_path = temp_dir.join(format!("{}.zip", pkg));
    let extract_stage = temp_dir.join("extracted");

    // 先把旧目录挪走，避免解压时冲突
    let old_dir = move_package_dir_aside(prefix, pkg);

    let download_result = download_with_progress(
        tool_id,
        &bundle.url,
        &archive_path,
        bundle.size,
        window,
    ).await;

    if let Err(e) = download_result {
        // 下载失败/取消：把旧目录恢复
        restore_old_package_dir(prefix, pkg, old_dir.as_ref());
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    // 校验
    ToolInstallProgress::simple(tool_id, "verifying", "校验文件完整性...").emit(window);
    if let Err(e) = verify_sha256(&archive_path, &bundle.sha256) {
        restore_old_package_dir(prefix, pkg, old_dir.as_ref());
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    // 解压
    if let Err(e) = extract_zip_with_progress(tool_id, &archive_path, &extract_stage, window) {
        restore_old_package_dir(prefix, pkg, old_dir.as_ref());
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    // 把解压内容放到目标位置。包内根目录应该是 hermes-agent/，也可能是直接文件。
    let target_dir = prefix.join("node_modules").join(pkg);
    let extracted_root: PathBuf = {
        let entries: Vec<_> = std::fs::read_dir(&extract_stage)
            .map_err(|e| format!("读取解压目录失败: {}", e))?
            .filter_map(|e| e.ok())
            .collect();
        if entries.len() == 1 && entries[0].file_type().map(|t| t.is_dir()).unwrap_or(false) {
            entries[0].path()
        } else {
            extract_stage.clone()
        }
    };

    // 如果目标目录已存在（不应该），清掉
    if target_dir.exists() {
        let _ = std::fs::remove_dir_all(&target_dir);
    }
    // 注意：std::env::temp_dir() 在 Windows 上是 C 盘，而 prefix（target/release/tools）
    // 通常在 D 盘。std::fs::rename 跨卷在 Windows 上 MoveFileExW 不支持（2026-09-04 实测
    // 跨盘必挂，导致 bundle 一直静默失败、降级到 npm 进而触发 postinstall GitHub 502）。
    // 这里先尝试同卷 rename，失败则改用 copy + remove_dir_all。
    match std::fs::rename(&extracted_root, &target_dir) {
        Ok(()) => {}
        Err(rename_err) => {
            log::warn!(
                "[tool_downloader] rename 跨卷失败，改用 copy: {} -> {} ({})",
                extracted_root.display(), target_dir.display(), rename_err
            );
            if let Err(copy_err) = copy_dir_recursive(&extracted_root, &target_dir) {
                // copy 也失败：清理临时目录 + 恢复旧目录
                let _ = std::fs::remove_dir_all(&temp_dir);
                restore_old_package_dir(prefix, pkg, old_dir.as_ref());
                return Err(format!(
                    "移动到目标目录失败（rename 跨卷 + copy 都失败）: rename={}, copy={}",
                    rename_err, copy_err
                ));
            }
            let _ = std::fs::remove_dir_all(&extracted_root);
        }
    }

    // 清理临时目录和旧目录
    let _ = std::fs::remove_dir_all(&temp_dir);
    if let Some(old) = old_dir {
        let _ = std::fs::remove_dir_all(old);
    }
    cleanup_old_dirs(prefix, pkg);

    ToolInstallProgress::simple(tool_id, "done", &format!("{} v{} 安装完成", pkg, target_version))
        .emit(window);

    Ok(())
}

#[cfg(test)]
mod downloader_tests {
    use super::*;

    /// 全新安装场景：tools/ 目录压根不存在，直接走 bundle 安装到空目录
    #[tokio::test]
    async fn fresh_install_hermes_on_clean_dir() {
        std::env::set_var(
            "GENHUB_TOOL_BUNDLE_URL",
            "file:///D:/codexhubcn/cc-switch-clone/tool-bundles/manifest.local.json",
        );
        let prefix = std::env::temp_dir().join(format!(
            "genhub-fresh-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        ));
        // 注意：prefix 自己也不存在，模拟用户第一次装
        assert!(!prefix.exists(), "全新安装前 prefix 不应存在: {}", prefix.display());

        let result =
            install_tool_from_bundle("hermes-agent", "0.21.0", &prefix, "hermes-agent", None).await;

        match result {
            Ok(()) => {
                let installed_pkg = prefix.join("node_modules").join("hermes-agent");
                assert!(installed_pkg.exists(), "装完包目录应存在: {}", installed_pkg.display());
                let content =
                    std::fs::read_to_string(installed_pkg.join("package.json")).unwrap();
                assert!(
                    content.contains("0.21.0"),
                    "全新安装后版本应为 0.21.0，实际: {}",
                    content
                );
            }
            Err(e) => panic!("全新安装失败: {}", e),
        }
        let _ = std::fs::remove_dir_all(&prefix);
    }

    /// 升级场景：当前已是 0.21.0，再次"升级"到 0.21.0 应当幂等成功
    /// （move_package_dir_aside 把旧目录挪开，装新目录，旧的随后被清理）
    #[tokio::test]
    async fn reinstall_hermes_same_version_is_idempotent() {
        std::env::set_var(
            "GENHUB_TOOL_BUNDLE_URL",
            "file:///D:/codexhubcn/cc-switch-clone/tool-bundles/manifest.local.json",
        );
        let prefix = std::env::temp_dir().join(format!(
            "genhub-reinstall-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        ));
        let _ = std::fs::remove_dir_all(&prefix);
        std::fs::create_dir_all(&prefix).unwrap();

        // 第一次装出 0.21.0
        let r1 = install_tool_from_bundle("hermes-agent", "0.21.0", &prefix, "hermes-agent", None).await;
        assert!(r1.is_ok(), "首次安装应成功: {:?}", r1);
        let installed_pkg = prefix.join("node_modules").join("hermes-agent");
        let first_content = std::fs::read_to_string(installed_pkg.join("package.json")).unwrap();
        assert!(first_content.contains("0.21.0"), "首次安装后版本应为 0.21.0: {}", first_content);

        // 第二次装（再点"升级"）：同版本应当幂等成功，不能因为"已存在"或"无变化"报错
        let r2 = install_tool_from_bundle("hermes-agent", "0.21.0", &prefix, "hermes-agent", None).await;
        assert!(r2.is_ok(), "同版本重装应幂等成功，不该报错: {:?}", r2);

        // 装完仍是 0.21.0
        let second_content = std::fs::read_to_string(installed_pkg.join("package.json")).unwrap();
        assert!(
            second_content.contains("0.21.0"),
            "重装后版本应仍为 0.21.0: {}",
            second_content
        );

        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[tokio::test]
    async fn local_bundle_install_upgrades_hermes() {
        // 2026-09-04 实测：用真实本地 file:// 清单 + 真实 286MB zip 走完
        // 拷贝→SHA256 校验→解压→跨盘 copy 整条链路，证明 bundle 直装可用
        std::env::set_var(
            "GENHUB_TOOL_BUNDLE_URL",
            "file:///D:/codexhubcn/cc-switch-clone/tool-bundles/manifest.local.json",
        );
        let prefix = std::env::temp_dir().join(format!(
            "genhub-dl-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        ));
        let _ = std::fs::remove_dir_all(&prefix);
        let pkg_dir = prefix.join("node_modules").join("hermes-agent");
        std::fs::create_dir_all(&pkg_dir).unwrap();
        let mut f = std::fs::File::create(pkg_dir.join("package.json")).unwrap();
        std::io::Write::write_all(
            &mut f,
            br#"{"name":"hermes-agent","version":"0.20.0"}"#,
        )
        .unwrap();

        let result =
            install_tool_from_bundle("hermes-agent", "0.21.0", &prefix, "hermes-agent", None).await;

        match result {
            Ok(()) => {
                let installed_pkg = prefix.join("node_modules").join("hermes-agent");
                let content =
                    std::fs::read_to_string(installed_pkg.join("package.json")).unwrap();
                assert!(
                    content.contains("0.21.0"),
                    "升级后版本应为 0.21.0，实际: {}",
                    content
                );
            }
            Err(e) => panic!("包下载/解压失败: {}", e),
        }
        let _ = std::fs::remove_dir_all(&prefix);
    }
}

fn restore_old_package_dir(prefix: &Path, pkg: &str, old_dir: Option<&PathBuf>) {
    let Some(old) = old_dir else { return };
    if !old.exists() { return; }
    let pkg_dir = prefix.join("node_modules").join(pkg);
    if pkg_dir.exists() {
        if let Err(e) = std::fs::remove_dir_all(&pkg_dir) {
            log::warn!("[tool_downloader] 清理半截目录失败: {} {}", pkg_dir.display(), e);
            return;
        }
    }
    if let Err(e) = std::fs::rename(old, &pkg_dir) {
        log::warn!("[tool_downloader] 恢复旧目录失败: {} -> {}: {}", old.display(), pkg_dir.display(), e);
    }
}

/// 递归复制目录及其内容（用于跨卷 rename 失败的回退）。Windows 上 std::env::temp_dir
/// 在 C 盘而 prefix 经常在 D 盘，跨卷 rename 不可靠，必须用 copy 兜底。
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ft.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if ft.is_symlink() {
            // 简化：bundle 内容都是实文件，符号链接直接拷贝目标
            let target = std::fs::read_link(&from)?;
            std::fs::copy(target, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
