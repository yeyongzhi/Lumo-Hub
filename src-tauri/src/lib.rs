mod home_metrics;
mod system_overview;
mod builtin_tools;
mod library_tools;
mod local_files;
mod note_files;
mod desktop;
mod desktop_cards;
mod reminders;
mod notifications;
mod home_feeds;
mod updates;
mod backup;
mod search;
mod recycle;
mod launcher;
mod automatic_backup;
mod library_actions;
mod app_icon;
mod app_scan;
mod commands;
mod db;
mod launch_sets;
mod models;
mod storage;

use models::AppSettings;
use rusqlite::Connection;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{Emitter, Manager};

pub struct AppState {
    pub db: Mutex<Connection>,
    pub data_dir: Mutex<PathBuf>,
    pub data_operation: Mutex<()>,
    pub clean_uninstall_requested: AtomicBool,
    pub recovery_error: Mutex<Option<String>>,
    pub paths: storage::StoragePaths,
    pub settings: Mutex<AppSettings>,
    pub shortcut_error: Mutex<Option<String>>,
    pub shortcut_capture: Mutex<Option<launcher::ShortcutCapture>>,
    pub backup_error: Mutex<Option<String>>,
    pub launching_sets: Mutex<HashSet<String>>,
}

static AUTOSTART_LAUNCH_DISPATCHED: AtomicBool = AtomicBool::new(false);

// 启动耗时打点：性能基线测量用，仅调试构建输出（lumo-startup <阶段> <毫秒>）。
#[cfg(debug_assertions)]
static START_TIME: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
#[cfg(debug_assertions)]
pub(crate) fn startup_log(stage: &str) {
    if let Some(start) = START_TIME.get() {
        eprintln!("lumo-startup {stage} {}ms", start.elapsed().as_millis());
    }
}
#[cfg(not(debug_assertions))]
pub(crate) fn startup_log(_stage: &str) {}

/// 登录自启动触发：数据就绪且无恢复错误时，在后台启动所有启用自启动的应用组。
/// 冷启动与已运行实例收到 --autostart 都会调度，进程内防重保证同一次登录只执行一次。
pub fn schedule_autostart_launch(app: &tauri::AppHandle) {
    if AUTOSTART_LAUNCH_DISPATCHED.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // 等待应用状态就绪（最多约 15 秒）；正常情况下 setup 同步创建状态，立即就绪。
        let state = {
            let mut waited = 0_u32;
            loop {
                if let Some(state) = app.try_state::<AppState>() {
                    break Some(state);
                }
                if waited >= 15_000 {
                    break None;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
                waited += 200;
            }
        };
        let Some(state) = state else {
            eprintln!("应用状态未就绪，本次登录跳过应用组自启动。");
            return;
        };
        // 恢复错误或数据库不可用时禁止执行组启动。
        if state
            .recovery_error
            .lock()
            .map(|error| error.is_some())
            .unwrap_or(true)
        {
            return;
        }
        let failures = launch_sets::launch_enabled_sets(&app, &state);
        if failures.is_empty() {
            return;
        }
        let summary = failures.join("\n");
        let _ = app.emit("lumo-launch-sets-autostart-result", summary.clone());
        if let Err(error) =
            crate::notifications::send(&app, "Lumo 应用组开机启动", &format!("部分成员未能启动：{summary}"))
        {
            eprintln!("应用组开机启动失败通知不可用：{error}");
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(debug_assertions)]
    let _ = START_TIME.set(std::time::Instant::now());
    // 调试构建可用 LUMO_HUB_NO_SINGLE_INSTANCE 跳过单实例（性能测量用）；正常构建保持单实例。
    #[cfg(debug_assertions)]
    let disable_single_instance = std::env::var("LUMO_HUB_NO_SINGLE_INSTANCE")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    #[cfg(not(debug_assertions))]
    let disable_single_instance = false;
    let mut builder = tauri::Builder::default();
    if !disable_single_instance {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // 登录自启触发的第二个实例保持静默，并把组启动调度交给已运行实例执行一次。
            if argv.iter().any(|arg| arg == "--autostart") {
                schedule_autostart_launch(app);
                return;
            }
            let minimal=app.try_state::<AppState>().and_then(|state|state.settings.lock().ok().map(|s|s.launcher.minimal_mode)).unwrap_or(false);
            if minimal && !argv.iter().any(|arg|arg=="--clean-uninstall") {
                let app=app.clone(); tauri::async_runtime::spawn_blocking(move||{let _=launcher::show(&app);});
            } else if let Some(_window)=app.get_webview_window("main") {
                // 复用托盘「打开 Lumo」的逻辑：自启动后的首次打开会一并恢复窗口位置与最大化状态。
                crate::desktop::show_main(app);
            }
            if argv.iter().any(|arg| arg == "--clean-uninstall") {
                if let Some(state) = app.try_state::<AppState>() {
                    state
                        .clean_uninstall_requested
                        .store(true, std::sync::atomic::Ordering::SeqCst);
                }
                let _ = app.emit("lumo-clean-uninstall", ());
            }
        }));
    }
    builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app,shortcut,event| {
            if event.state() != tauri_plugin_global_shortcut::ShortcutState::Pressed { return; }
            if let Some(state) = app.try_state::<AppState>() {
                match state.shortcut_capture.try_lock() {
                    Ok(capture) if capture.is_some() => {
                        if shortcut == &launcher::capture_alt_space() {
                            let _ = app.emit("lumo-shortcut-captured", "Alt+Space");
                        }
                        return;
                    }
                    Err(_) => return,
                    _ => {}
                }
            }
            launcher::toggle(app);
        }).build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let paths = storage::resolve_paths().map_err(std::io::Error::other)?;
            let mut recovery_error = paths.recovery_error.clone();
            let database = if recovery_error.is_none() {
                (|| {
                    for folder in ["icons", "logs", "backups"] {
                        std::fs::create_dir_all(paths.data_dir.join(folder))
                            .map_err(|e| format!("无法创建数据目录：{e}"))?;
                    }
                    db::open(&paths.data_dir.join("app.db"))
                })()
            } else {
                Err("需要恢复数据目录".to_string())
            };
            startup_log("paths-resolved");
            let (connection, settings) = match database {
                Ok(mut connection) => { let mut settings=storage::load_settings(&paths.data_dir); note_files::migrate(&paths.data_dir,&mut connection,&settings).map_err(std::io::Error::other)?; note_files::load_tags(&paths.data_dir,&mut settings).map_err(std::io::Error::other)?; storage::save_settings(&paths.data_dir,&settings).map_err(std::io::Error::other)?; (connection,settings) },
                Err(error) => {
                    if recovery_error.is_none() {
                        recovery_error = Some(error);
                    }
                    (
                        db::open(std::path::Path::new(":memory:"))
                            .map_err(std::io::Error::other)?,
                        AppSettings::default(),
                    )
                }
            };
    app.manage(AppState {
        db: Mutex::new(connection),
        data_dir: Mutex::new(paths.data_dir.clone()),
        data_operation: Mutex::new(()),
        clean_uninstall_requested: AtomicBool::new(false),
        recovery_error: Mutex::new(recovery_error),
        paths,
        settings: Mutex::new(settings),
        shortcut_error: Mutex::new(None), shortcut_capture: Mutex::new(None), backup_error: Mutex::new(None),
        launching_sets: Mutex::new(HashSet::new()),
    });
            startup_log("db-ready");
            app.manage(home_metrics::MetricsState::default());
            app.manage(desktop_cards::CardWindowState::default());
            builtin_tools::start(app.handle().clone());
            desktop::setup(app.handle()).map_err(std::io::Error::other)?;
            startup_log("main-window-shown");
            // 统一协调开机自启动：Lumo 设置与应用组共同决定 Run 项；旧版本写入的命令格式也会在此重写。
            if let Some(state) = app.try_state::<AppState>() {
                if let Err(error) = desktop::coordinate_autostart(&state) {
                    eprintln!("开机自启动状态协调失败：{error}");
                    let _ = app.emit("lumo-autostart-error", error);
                }
            }
            if desktop::is_autostart_launch() {
                schedule_autostart_launch(app.handle());
            }
            reminders::start(app.handle().clone());
            automatic_backup::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label()=="quick-launch" {
                match event { tauri::WindowEvent::Focused(false)=>{let _=window.hide();},
                    tauri::WindowEvent::CloseRequested { api,.. }=>{api.prevent_close();let _=window.hide();}, _=>{} }
            }
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            system_overview::system_overview, home_metrics::home_metrics, home_metrics::open_home_disk, home_metrics::open_network_settings,
            builtin_tools::save_tool_png, builtin_tools::open_builtin_tool, builtin_tools::notify_timer_finished, builtin_tools::clipboard_history, builtin_tools::clipboard_pause, builtin_tools::clipboard_delete, builtin_tools::clipboard_copy,
            local_files::read_local,local_files::write_local,desktop::close_main, desktop::export_markdown,
            search::search_resources, updates::check_app_update, updates::get_release_notes,
            recycle::list_trash, recycle::restore_trash, recycle::purge_trash,
            launcher::show_launcher, launcher::hide_launcher, launcher::open_startup_view, launcher::open_main_page, launcher::configure_launcher, launcher::set_shortcut_capture, launcher::launcher_status,
            automatic_backup::run_auto_backup, automatic_backup::auto_backup_status,
            library_actions::resource_health, library_actions::reveal_resource, library_actions::batch_resources,
            library_actions::launch_resource_elevated,
            commands::bootstrap_state,
            commands::recover_data_directory,
            commands::clean_uninstall,
            commands::set_setting,
            commands::complete_welcome,
            commands::list_notes,
            commands::note_file_issues,
            commands::create_note,
            commands::update_note,
            commands::delete_note,
            commands::list_stickies,
            commands::create_sticky,
            commands::update_sticky,
            commands::delete_sticky,
            commands::list_countdowns,
            reminders::test_notification, notifications::open_notification_settings,
            commands::create_countdown,
            commands::update_countdown,
            commands::delete_countdown,
            commands::list_resources,
            commands::create_resource,
            library_tools::find_duplicate, library_tools::preview_targets, library_tools::save_launch_options, library_tools::read_icon, library_tools::reorder_groups,
            commands::update_resource,
            commands::delete_resource,
            commands::toggle_favorite,
            commands::list_groups,
            commands::create_group,
            commands::rename_group,
            commands::delete_group,
            commands::move_resource,
            commands::scan_applications,
            commands::resource_publishers,
            commands::import_scan_candidates,
            commands::launch_resource,
            commands::launch_common,
            launch_sets::list_launch_sets,
            launch_sets::create_launch_set,
            launch_sets::update_launch_set,
            launch_sets::duplicate_launch_set,
            launch_sets::delete_launch_set,
            launch_sets::launch_launch_set,
            home_feeds::fetch_home_feed,
            commands::common_launcher_icons,
            commands::relocate_resource,
            commands::search_all,
            commands::move_data_directory,
            commands::restore_default_data_directory,
            backup::export_backup,
            backup::inspect_backup,
            backup::open_backup_folder,
            backup::restore_backup,
            desktop_cards::desktop_cards_list,
            desktop_cards::desktop_cards_get,
            desktop_cards::desktop_cards_create,
            desktop_cards::desktop_cards_rename,
            desktop_cards::desktop_cards_update_identity,
            desktop_cards::desktop_cards_set_locked,
            desktop_cards::desktop_cards_delete,
            desktop_cards::desktop_cards_add_items,
            desktop_cards::desktop_cards_drop_items,
            desktop_cards::desktop_cards_remove_item,
            desktop_cards::desktop_cards_relocate_item,
            desktop_cards::desktop_cards_open_item,
            desktop_cards::desktop_cards_reveal_item,
            desktop_cards::desktop_cards_move_items, desktop_cards::desktop_cards_target_at,
            desktop_cards::desktop_cards_save_geometry,
            desktop_cards::desktop_cards_avoid_overlap,
            desktop_cards::desktop_cards_reset_position,
            desktop_cards::desktop_cards_set_style,
            desktop_cards::desktop_cards_set_visibility,
            desktop_cards::desktop_cards_set_geometry,
            desktop_cards::desktop_cards_reorder,
            desktop_cards::desktop_cards_reorder_items,
            desktop_cards::desktop_cards_open_storage_folder,
            desktop_cards::desktop_cards_set_interactive,
            desktop_cards::desktop_cards_sync,
        ])
        .run(tauri::generate_context!())
        .expect("Lumo-Hub 启动失败");
}
