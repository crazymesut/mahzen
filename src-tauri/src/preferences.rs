//! Settings as the app applies them: language, launch at login, the panel shortcut
//! and the tray count; plus the commands the settings window uses.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::engine::Engine;
use crate::error::{AppError, AppResult};
use crate::i18n::{self, Locale};
use crate::platform::{self, TerminalSpec};
use crate::providers::{self, ProviderInfo};
use crate::settings::{Settings, SettingsStore};

pub const CHANGED_EVENT: &str = "settings:changed";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub locale: Locale,
    pub locales: [Locale; 2],
    /// `macos`, `windows` or `linux`.
    pub platform: &'static str,
    pub version: String,
    /// Whether the panel material is translucent.
    pub glass: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub terminals: &'static [TerminalSpec],
    pub providers: Vec<ProviderInfo>,
    /// `DOCKER_HOST` from the environment, if set.
    pub docker_host: Option<String>,
    /// Address the engine currently answers on.
    pub connected_host: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    settings: Settings,
    locale: Locale,
}

/// Applies the saved settings at startup.
pub fn apply_at_startup(app: &AppHandle) {
    let settings = app.state::<SettingsStore>().get();
    sync_autostart(app, settings.launch_at_login).ok();
    if let Err(error) = register_shortcut(app, &settings.shortcut) {
        eprintln!("{error}");
    }
}

fn sync_autostart(app: &AppHandle, enabled: bool) -> AppResult<()> {
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(!enabled);
    if current == enabled {
        return Ok(());
    }
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| AppError::t("error.settings.autostart", &[("reason", &e.to_string())]))
}

fn register_shortcut(app: &AppHandle, shortcut: &str) -> AppResult<()> {
    let manager = app.global_shortcut();
    manager.unregister_all().ok();
    if shortcut.is_empty() {
        return Ok(());
    }
    manager.register(shortcut).map_err(|e| {
        AppError::t(
            "error.settings.shortcut",
            &[("shortcut", shortcut), ("reason", &e.to_string())],
        )
    })
}

pub fn app_info(app: &AppHandle) -> AppInfo {
    AppInfo {
        locale: i18n::locale(),
        locales: Locale::ALL,
        platform: std::env::consts::OS,
        version: app.package_info().version.to_string(),
        glass: crate::panel::has_glass(app),
    }
}

#[tauri::command]
pub fn app_info_get(app: AppHandle) -> AppInfo {
    app_info(&app)
}

#[tauri::command]
pub fn settings_get(app: AppHandle) -> SettingsView {
    let engine = app.state::<Engine>();
    let settings = app.state::<SettingsStore>().get();
    SettingsView {
        providers: providers::list(engine.env(), &settings),
        settings,
        terminals: platform::terminals(),
        docker_host: engine.env().docker_host.clone(),
        connected_host: engine.connection().map(|c| c.host),
    }
}

/// Saves and applies the settings. They are saved even if applying one part fails;
/// the error then says which part.
#[tauri::command]
pub fn settings_save(app: AppHandle, settings: Settings) -> AppResult<Settings> {
    let previous = app.state::<SettingsStore>().get();
    let saved = app.state::<SettingsStore>().save(settings)?;

    let locale = saved.locale();
    i18n::set_locale(locale);
    let _ = app.emit(
        CHANGED_EVENT,
        Changed {
            settings: saved.clone(),
            locale,
        },
    );
    crate::tray::refresh(&app);
    app.state::<Engine>().wake();
    crate::engine::publish(&app);

    let mut result = Ok(());
    if saved.launch_at_login != previous.launch_at_login {
        result = result.and(sync_autostart(&app, saved.launch_at_login));
    }
    if saved.check_updates && !previous.check_updates {
        app.state::<crate::updates::Updates>().wake();
    }
    if saved.shortcut != previous.shortcut {
        result = result.and(register_shortcut(&app, &saved.shortcut));
    }
    result.map(|()| saved)
}
