#![allow(dependency_on_unit_never_type_fallback)]
mod announcement;
mod api_logger;
mod code_runner;
mod config_writer;
mod cron_scheduler;
mod db;
mod gateway;
mod git_ops;
mod mcp;
mod mcp_client;
mod process;
mod session_cleanup;
pub mod binary_parser;
mod skills;
mod terminal;
mod usage;
mod sandbox;
mod orchestrator;
mod commands;
mod crypto;
mod tool_downloader;
use crate::orchestrator::{run_subagents, summarize_discussion, save_multiagent_session, get_multiagent_sessions, get_multiagent_results, delete_multiagent_session};

use gateway::{start_local_gateway, stop_local_gateway, local_gateway_status, get_gateway_local_url, build_gateway_url};
use skills::{get_skills_index, get_skillhub_status, install_skill, ping_skillhub, search_skills, uninstall_skill, get_tool_skills, add_skill_to_index, remove_skill_from_index, upload_skills_json, get_installed_skills, install_skill_from_market, install_skill_via_npm, get_bundled_skills, preview_local_skill, install_local_skill, install_saved_skill};
use session_cleanup::{cleanup_sessions_cache, estimate_cleanable_space};
use db::Database;
use tauri::Manager;
use tauri::Emitter;

use std::os::windows::process::CommandExt;
use serde::Deserialize;
use reqwest;

/* ── codexhub:// 自定义协议（Skills中心 一键安装） ── */
#[cfg(windows)]
fn register_codexhub_protocol() {
    let exe = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return,
    };
    if exe.is_empty() {
        return;
    }
    let command = format!("\"{}\" \"%1\"", exe);
    // HKCU（当前用户，免管理员）注册 codexhub:// 协议
    let _ = std::process::Command::new("cmd")
        .args(["/c", "reg", "add", "HKCU\\Software\\Classes\\codexhub", "/ve", "/t", "REG_SZ", "/d", "URL:codexhub Protocol", "/f"])
        .creation_flags(0x08000000)
        .status();
    let _ = std::process::Command::new("cmd")
        .args(["/c", "reg", "add", "HKCU\\Software\\Classes\\codexhub", "/v", "URL Protocol", "/t", "REG_SZ", "/d", "", "/f"])
        .creation_flags(0x08000000)
        .status();
    let _ = std::process::Command::new("cmd")
        .args(["/c", "reg", "add", "HKCU\\Software\\Classes\\codexhub\\shell\\open\\command", "/ve", "/t", "REG_SZ", "/d", &command, "/f"])
        .creation_flags(0x08000000)
        .status();
}

#[derive(Deserialize)]
struct WordPressSkill {
    #[allow(dead_code)] slug: String,
    name: String,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    npm_package: String,
}

/// 从 WordPress Skills中心 拉取技能信息并按可用方式安装
async fn fetch_and_install_skill(app: tauri::AppHandle, slug: String) -> Result<String, String> {
    let url = format!("https://agent.eake.cn/wp-json/ylan/v1/skills/{}", slug);
    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await;
    match resp {
        Ok(r) if r.status().is_success() => {
            let skill: WordPressSkill = r
                .json()
                .await
                .map_err(|e| format!("解析技能信息失败: {}", e))?;
            // 1) 优先 WordPress 自带 download_url
            if !skill.download_url.is_empty() {
                if let Ok(msg) = install_skill_from_market(
                    app.clone(),
                    slug.clone(),
                    skill.name.clone(),
                    skill.download_url.clone(),
                )
                .await
                {
                    return Ok(msg);
                }
            }
            // 2) WordPress 自带 npm_package
            if !skill.npm_package.is_empty() {
                if let Ok(msg) = install_skill_via_npm(
                    app.clone(),
                    skill.npm_package.clone(),
                    slug.clone(),
                    skill.name.clone(),
                )
                .await
                {
                    return Ok(msg);
                }
            }
            // 3) 兜底：从 GenHub 自有市场（lightmake.site）安装
            install_skill_from_market(app, slug.clone(), skill.name.clone(), "".to_string()).await
        }
        // WordPress 无该技能 → 从 lightmake.site 兜底
        _ => install_skill_from_market(app, slug.clone(), slug.clone(), "".to_string()).await,
    }
}

/// 处理 codexhub://install?slug=xxx 深链
fn handle_codexhub_deeplink(app: tauri::AppHandle, url: String) {
    if !url.starts_with("codexhub://install") {
        return;
    }
    let slug = match url.split("slug=").nth(1) {
        Some(s) => s.split('&').next().unwrap_or("").to_string(),
        None => return,
    };
    if slug.is_empty() {
        return;
    }
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        match fetch_and_install_skill(app_clone.clone(), slug.clone()).await {
            Ok(msg) => {
                let _ = app_clone.emit(
                    "codexhub-toast",
                    serde_json::json!({"message": msg, "success": true}),
                );
            }
            Err(e) => {
                let _ = app_clone.emit(
                    "codexhub-toast",
                    serde_json::json!({"message": format!("安装失败: {}", e), "success": false}),
                );
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 捕获首次启动时的深链参数（codexhub://install?slug=xxx）
    let startup_args: Vec<String> = std::env::args().collect();
    let startup_url = startup_args.iter().find(|a| a.starts_with("codexhub://")).cloned();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let app = app.clone();
            // 第二次启动时：根据参数决定行为
            if let Some(url) = args.iter().find(|a| a.starts_with("codexhub://install")) {
                handle_codexhub_deeplink(app.clone(), url.clone());
            } else {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .on_window_event(|window, event| {
            let app = window.app_handle();
            // z-order 跟随主窗口焦点：主窗口在前→浮窗置顶；切到其他 app→浮窗一起沉底
            if let tauri::WindowEvent::Focused(focused) = event {
                if let Some(overlay) = app.get_webview_window("skill-overlay") {
                    if window.label() == "main" {
                        let _ = overlay.set_always_on_top(*focused);
                    } else if window.label() == "skill-overlay" && *focused {
                        let _ = overlay.set_always_on_top(true);
                    }
                }
            }
            // 主窗口移动/缩放时，技能浮窗持续吸附到主窗口右侧、上下各缩进 5px
            if window.label() == "main" {
                if let tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) = event {
                    if let Some(overlay) = app.get_webview_window("skill-overlay") {
                        if let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) {
                            let new_y = pos.y;
                            let new_h = size.height.saturating_sub(8);
                            let new_x = pos.x + size.width as i32 - 16;
                            let _ = overlay.set_position(tauri::PhysicalPosition::new(new_x, new_y));
                            let _ = overlay.set_size(tauri::PhysicalSize::new(184, new_h));
                        }
                    }
                }
            }
        })
        .setup(move |app| {
            // ═══════════════════════════════════════════════════════════
            // WebView2 缓存清理：仅「首次启动」清理一次（用哨兵文件标记），
            // 避免每次启动都删除 EBWebView → 其中 localStorage（风险同意/设置）
            // 被清空，否则每次启动都会重走 welcome + 环境检测流程。
            // 跨用户加密冲突仅在首次初始化时出现，一次性清理已足够。
            // ═══════════════════════════════════════════════════════════
            if let Ok(local_dir) = app.path().app_local_data_dir() {
                let cleaned_flag = local_dir.join(".webview_cache_cleared");
                if !cleaned_flag.exists() {
                    for sub in ["EBWebView", "Cache", "Code Cache", "GPUCache", "WebKit"] {
                        let p = local_dir.join(sub);
                        if p.exists() {
                            let _ = std::fs::remove_dir_all(&p);
                        }
                    }
                    let _ = std::fs::write(&cleaned_flag, "");
                }
            }

            // 注册 codexhub:// 协议（Windows），使 Skills中心 一键安装可用
            #[cfg(windows)]
            register_codexhub_protocol();
            // 处理首次启动时的深链（codexhub://install?slug=xxx）
            if let Some(url) = startup_url {
                handle_codexhub_deeplink(app.handle().clone(), url);
            }
            let database = Database::init(&app.handle())?;
            // Phase C: once（一次性放行）权限模式仅本运行期间有效，启动即恢复 ask
            commands::harness_tools::reset_once_perm_mode(&database);
            // auto-start 网关：在 manage 之前查询（manage 后 database 被 State 吞掉）
            let auto_start_provider = database.get_providers()
                .ok()
                .and_then(|ps| ps.into_iter().find(|p| p.enabled && p.api_key.is_some()));

            // 记录当前版本到数据库，供日志排查
            {
                let _ = database.set_setting("last_version", &get_app_version());
                let _ = database.set_setting("last_build_timestamp", &get_build_timestamp());
            }

            let db_for_scheduler = database.clone();
            app.manage(database);

            // 启动 cron 定时任务调度器
            let scheduler = cron_scheduler::init_scheduler(
                std::sync::Arc::new(parking_lot::Mutex::new(db_for_scheduler)),
            );
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                scheduler.start_all(app_handle).await;
            });

            // 本地网关状态
            let gateway_state = gateway::GatewayState::new();
            // 初始化 app_data_dir
            if let Ok(data_dir) = app.path().app_data_dir() {
                *gateway_state.app_data_dir.write() = data_dir.to_string_lossy().to_string();
                log::info!("[gateway] app_data_dir set to: {}", data_dir.to_string_lossy());
            } else {
                log::error!("[gateway] app_data_dir FAILED to get path");
            }
            let gateway_state_arc = gateway_state.clone();
            app.manage(gateway_state);

            // P3: MCP client 注册表（缓存工具定义，按需重连 server）
            app.manage(crate::mcp_client::McpRegistry::default());

            // 日志：debug 和 release 都启用，release 写入文件便于排查
            {
                use tauri_plugin_log::{Target, TargetKind};
                let (level, targets) = if cfg!(debug_assertions) {
                    (
                        log::LevelFilter::Info,
                        vec![
                            Target::new(TargetKind::Stdout),
                            Target::new(TargetKind::Webview),
                        ],
                    )
                } else {
                    (
                        log::LevelFilter::Info,
                        vec![
                            Target::new(TargetKind::Stdout),
                            Target::new(TargetKind::LogDir { file_name: None }),
                        ],
                    )
                };
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(level)
                        .targets(targets)
                        .build(),
                )?;
            }

            // 系统托盘
            use tauri::tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState};
            let tray_menu = tauri::menu::MenuBuilder::new(app)
                    .item(&tauri::menu::MenuItemBuilder::with_id("show", "显示 GenHub").build(app)?)
                    .item(&tauri::menu::MenuItemBuilder::with_id("quit", "退出 GenHub").build(app)?)
                    .build()?;
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().unwrap_or_else(|| {
                    log::warn!("[tray] warning: no default window icon found");
                    tauri::image::Image::new(&[0u8, 0, 0, 0], 1, 1)
                }))
                .menu(&tray_menu)
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "quit" => { app.exit(0); }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            // ── 本地网关自动启动 ──
            if let Some(p) = auto_start_provider {
                let base_url = p.base_url.clone();
                let api_key = p.api_key.clone().unwrap_or_default();
                let port = 7899u16;
                // parse_upstream 直接从 provider base_url 解析出 origin 和 path_prefix
                let (origin, path_prefix) = gateway::parse_upstream(&base_url);
                *gateway_state_arc.upstream_origin.write() = origin.clone();
                *gateway_state_arc.upstream_path_prefix.write() = path_prefix.clone();
                *gateway_state_arc.api_key.write() = api_key;
                *gateway_state_arc.port.write() = port;
                *gateway_state_arc.running.write() = true; // 立即标记运行中
                log::info!("[gateway] auto-starting on 127.0.0.1:{} (upstream: {}{})", port, origin, path_prefix);
                let gs = gateway_state_arc.clone();
                tauri::async_runtime::spawn(async move {
                    // run_server 内部 spawn 真正的 axum 服务器
                    let handle = gateway::run_server(gs.clone());
                    *gs.handle.write() = Some(handle);
                });
            } else {
                log::info!("[gateway] no enabled provider found, skipping auto-start");
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Settings
            commands::settings::get_setting,
            commands::settings::set_setting,
            commands::settings::export_all_configs,
            commands::settings::import_all_configs,
            // Tools
            commands::tools::get_cli_tools,
            commands::tools::get_cli_tools_with_installed,
            commands::tools::get_active_provider_for_tool,
            commands::tools::activate_provider_for_tool,
            commands::tools::save_config_template,
            commands::tools::update_config_template,
            commands::tools::delete_config_template,
            commands::tools::apply_config_template,
            commands::tools::save_detection_cache,
            commands::tools::load_detection_cache,
            commands::tools::has_detected_before,
            commands::tools::clear_detection_cache,
            commands::tools::install_npm_package,
            commands::tools::open_url,
            commands::tools::open_preview_tab,
            commands::tools::launch_tool,
            commands::tools::detect_installed_tools_cmd,
            commands::tools::detect_tools_detail,
            commands::tools::get_tool_local_version,
            commands::tools::get_tool_npm_version,
            commands::tools::upgrade_npm_tool,
            commands::tools::upgrade_npm_tool_with_progress,
            commands::tools::install_npm_tool,
            commands::tools::install_npm_tool_with_progress,
            commands::tools::cancel_tool_install,
            commands::tools::install_download_tool,
            commands::tools::open_install_page,
            commands::tools::diagnose_tool_conflicts,
            commands::tools::check_tool_upgrade,
            commands::tools::uninstall_npm_tool,
            commands::tools::get_all_tool_configs,
            commands::tools::get_current_tool_config,
            // Terminal commands
            terminal::create_terminal_session,
            terminal::write_terminal,
            terminal::close_terminal,
            terminal::resize_terminal,
            terminal::list_terminals,
            // Announcement command
            announcement::get_announcement,
            // Skill commands
            get_skillhub_status,
            ping_skillhub,
            get_skills_index,
            search_skills,
            install_skill,
            uninstall_skill,
            get_tool_skills,
            get_bundled_skills,
            add_skill_to_index,
            remove_skill_from_index,
            upload_skills_json,
            get_installed_skills,
            install_skill_from_market,
            install_skill_via_npm,
            preview_local_skill,
            install_local_skill,
            commands::memory::upload_skill_local,
            commands::memory::get_skill_readme,
            commands::memory::reinstall_skill_local,
            commands::memory::export_skill_zip,
            install_saved_skill,
            commands::memory::parse_binary_file,
            // Agent Chat commands (real Agent PTY dialogue)
            commands::agent_chat::agent_chat_start,
            commands::agent_chat::agent_chat_send,
            commands::agent_chat::agent_chat_stop,
            commands::agent_chat::agent_chat_list,
            commands::agent_chat::agent_chat_check,
            // Code runner
            code_runner::execute_code,
            code_runner::save_editor_file,
            code_runner::get_workspace_dir,
            // Sandbox
            sandbox::create_sandbox_session,
            sandbox::execute_sandbox_code,
            sandbox::stop_sandbox,
            sandbox::cleanup_sandbox,
            sandbox::get_sandbox_info,
            sandbox::list_sandbox_sessions,
            // Git operations
            git_ops::get_git_status,
            git_ops::git_commit,
            git_ops::get_git_log,
            git_ops::git_push,
            git_ops::git_pull,
            git_ops::get_git_branches,
            // GitHub commands
            git_ops::git_clone,
            git_ops::get_github_url,
            git_ops::git_init,
            git_ops::git_diff_file,
            // File commands
            commands::misc::read_file_content,
            commands::misc::write_file_content,
            // Workspace commands
            commands::misc::pick_folder,
            commands::misc::get_workspace_dir_config,
            commands::misc::set_workspace_dir,
            commands::misc::read_dir_entries,
            // MCP commands
            commands::mcp_cmd::get_mcp_servers,
            commands::mcp_cmd::get_mcp_server,
            commands::mcp_cmd::add_mcp_server,
            commands::mcp_cmd::update_mcp_server,
            commands::mcp_cmd::delete_mcp_server,
            commands::mcp_cmd::get_mcp_server_tools,
            commands::mcp_cmd::get_tool_mcp_servers,
            commands::mcp_cmd::toggle_mcp_server_tool,
            commands::mcp_cmd::refresh_mcp_tools,
            commands::mcp_cmd::get_discovered_mcp_tools,
            commands::mcp_cmd::sync_mcp_config,
            commands::mcp_cmd::read_mcp_config,
            commands::mcp_cmd::get_mcp_topology,
            commands::mcp_cmd::start_all_mcp,
            commands::mcp_cmd::stop_all_mcp,
            commands::mcp_cmd::start_mcp_server,
            commands::mcp_cmd::stop_mcp_server,
            // Usage stats
            commands::provider::get_usage_stats,
            commands::provider::get_total_usage,
            commands::provider::get_daily_usage,
            // Skill overlay
            commands::provider::get_main_window_rect,
            commands::provider::toggle_skill_overlay,
            commands::provider::log_skill_invoke,
            commands::provider::get_recent_skill_invokes,
            commands::provider::dedup_skill_invoke_log,
            commands::provider::dedup_skill_invoke_log_all,
            // Usage alerts
            commands::provider::get_cost_breakdown,
            commands::provider::get_usage_alerts,
            commands::provider::save_usage_alert,
            commands::provider::delete_usage_alert,
            // Provider management
            commands::provider::get_providers,
            commands::provider::get_provider,
            commands::provider::add_provider,
            commands::provider::delete_provider,
            commands::provider::set_provider_api_key,
            commands::provider::set_provider_model,
            commands::provider::set_provider_pricing,
            commands::provider::get_provider_default_model,
            // Model list
            commands::provider::fetch_provider_models,
            commands::provider::fetch_all_provider_models,
            commands::provider::fetch_provider_models_with_key,
            commands::provider::fetch_provider_models_detailed,
            commands::provider::get_free_quota_priority,
            commands::provider::set_free_quota_priority,
            commands::provider::check_free_providers,
            commands::provider::bootstrap_free_quota,
            // App control
            commands::provider::exit_app,
            commands::provider::hide_to_tray,
            commands::provider::bring_window_to_front,
            // Window control
            commands::provider::maximize_window,
            commands::provider::unmaximize_window,
            commands::provider::is_window_maximized,
            // Version & update
            get_app_version,
            commands::chat::check_latest_version,
            commands::chat::download_and_install,
            // Chat commands
            commands::chat::get_tool_api_config,
            commands::chat::get_chat_sessions,
            commands::chat::create_chat_session,
            commands::chat::get_chat_messages,
            commands::chat::get_tool_activity,
            commands::chat::get_audit_log,
            // Phase 1: 事件溯源会话日志
            commands::event_log::list_sessions,
            commands::event_log::replay_session_events,
            // Phase 2: capability seam 权限
            commands::capability::get_capabilities,
            commands::capability::get_capability_deny,
            commands::capability::set_capability_deny,
            commands::capability::apply_capability_profile,
            commands::chat::send_chat_message,
            commands::chat::rename_chat_session,
            commands::chat::delete_chat_session,
            commands::chat::stream_chat,
            commands::chat::stop_chat,
            // Harness 工具运行时（内置文件/Shell 工具 + 权限门控）
            commands::harness_tools::get_harness_settings,
            commands::harness_tools::set_harness_settings,
            commands::harness_tools::resolve_permission,
            // P3: MCP 工具接入 harness 执行链
            mcp_client::get_mcp_tools,
            // Phase 4：外部插件（进程桥插件）管理
            commands::external_plugin::list_external_plugins,
            commands::external_plugin::refresh_external_plugins,
            // 首次启动环境检测
            commands::misc::check_install_env,
            // Cache management
            commands::chat::clear_all_cache,
            // Session cache cleanup
            estimate_cleanable_space,
            cleanup_sessions_cache,
            // Memory files
            commands::memory::get_memory_files,
            commands::memory::save_memory_file,
            commands::memory::read_file_base64,
            commands::memory::read_file_text,
            commands::memory::capture_screen,
            commands::memory::capture_immediate,
            commands::memory::get_visible_windows,
            commands::memory::delete_memory_file,
            commands::memory::summarize_memory_file,
            // Cron jobs
            commands::misc::get_cron_jobs,
            commands::misc::add_cron_job,
            commands::misc::toggle_cron_job,
            commands::misc::delete_cron_job,
            // Multi-Agent orchestrator
            run_subagents,
            summarize_discussion,
            save_multiagent_session,
            get_multiagent_sessions,
            get_multiagent_results,
            delete_multiagent_session,
            // Local gateway
            start_local_gateway,
            stop_local_gateway,
            local_gateway_status,
            get_gateway_local_url,
            build_gateway_url,
            // GenHub account
            commands::misc::genhub_login,
            commands::misc::genhub_report_usage,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// ===== Functions kept in lib.rs (used by setup) =====

/// 获取应用版本号
#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// 构建时间戳（build.rs 编译时注入），每次 recompile 都会变化
fn get_build_timestamp() -> String {
    env!("BUILD_TIMESTAMP").to_string()
}
