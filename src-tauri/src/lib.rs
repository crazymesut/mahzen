//! Mahzen: manage the Docker engine and containers from the menu bar.

mod containers;
mod details;
mod disk;
mod engine;
mod error;
mod exec;
mod i18n;
mod images;
mod logs;
mod networks;
mod panel;
mod platform;
mod preferences;
mod providers;
mod settings;
mod tray;
mod updates;
mod views;
mod volumes;

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};

#[tauri::command]
fn app_quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn clipboard_write(app: AppHandle, text: String) -> AppResult<()> {
    app.clipboard()
        .write_text(text)
        .map_err(|e| AppError::t("error.clipboard", &[("reason", &e.to_string())]))
}

/// Opens a web address in the default browser. Only http(s) is allowed.
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> AppResult<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(AppError::t("error.openUrlScheme", &[("url", &url)]));
    }
    app.opener().open_url(&url, None::<&str>).map_err(|e| {
        AppError::t(
            "error.openUrl",
            &[("url", &url), ("reason", &e.to_string())],
        )
    })
}

pub fn run() {
    let shortcuts = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                panel::toggle_without_tray(app);
            }
        })
        .build();

    tauri::Builder::default()
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(shortcuts)
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(panel::PanelState::default())
        .manage(containers::Live::default())
        .manage(details::StatsTasks::default())
        .manage(images::ImageCache::default())
        .manage(logs::Sessions::default())
        .manage(updates::Updates::default())
        .invoke_handler(tauri::generate_handler![
            app_quit,
            clipboard_write,
            open_url,
            panel::panel_glass,
            panel::panel_hide,
            panel::panel_resize,
            engine::engine_status,
            engine::engine_refresh,
            engine::engine_toggle,
            containers::containers_list,
            containers::container_action,
            containers::group_action,
            containers::containers_stop_all,
            containers::container_remove,
            containers::containers_prune,
            details::container_detail,
            details::stats_watch,
            details::stats_unwatch,
            disk::disk_usage,
            disk::build_cache_prune,
            images::images_list,
            images::image_remove,
            images::images_prune_preview,
            images::images_prune,
            logs::logs_open,
            logs::logs_subscribe,
            logs::logs_save,
            networks::networks_list,
            networks::network_remove,
            networks::networks_prune,
            exec::exec_open,
            preferences::app_info_get,
            preferences::settings_get,
            preferences::settings_save,
            views::settings_open,
            volumes::volumes_list,
            volumes::volume_remove,
            volumes::volumes_prune,
            updates::update_status,
            updates::update_check,
            updates::update_install,
        ])
        .setup(|app| {
            let settings = settings::SettingsStore::load(app.handle());
            i18n::set_locale(settings.get().locale());
            app.manage(settings);
            app.manage(engine::Engine::new(platform::Env::current()));

            platform::configure_app(app);
            panel::create(app.handle())?;
            tray::create(app.handle())?;
            preferences::apply_at_startup(app.handle());
            engine::spawn_monitor(app.handle().clone());
            updates::spawn_checker(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Mahzen failed to start");
}
