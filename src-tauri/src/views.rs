//! Regular windows next to the panel: settings and logs. Every window loads the same
//! frontend, which picks its view from the window label.

use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::error::AppResult;
use crate::i18n::t;

pub const SETTINGS_LABEL: &str = "settings";

fn show(window: &WebviewWindow) -> AppResult<()> {
    window.show()?;
    window.unminimize()?;
    window.set_focus()?;
    Ok(())
}

#[tauri::command]
pub fn settings_open(app: AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        return show(&window);
    }
    let window =
        WebviewWindowBuilder::new(&app, SETTINGS_LABEL, WebviewUrl::App("index.html".into()))
            .title(t("settings.windowTitle", &[]))
            .inner_size(760.0, 640.0)
            .min_inner_size(640.0, 480.0)
            .center()
            .visible(false)
            .build()?;
    show(&window)
}

pub fn open_logs(app: &AppHandle, label: &str, title: &str) -> AppResult<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(760.0, 560.0)
        .min_inner_size(520.0, 320.0)
        // The log view is dark in both themes, like a terminal.
        .theme(Some(Theme::Dark))
        .center()
        .visible(false)
        .build()?;
    show(&window)?;
    Ok(window)
}
