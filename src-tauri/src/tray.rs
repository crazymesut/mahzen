//! Menü çubuğu (sistem tepsisi) simgesi.

use tauri::AppHandle;
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};

use crate::{panel, platform};

const ID: &str = "mahzen";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        // Şablon simge: macOS açık ve koyu menü çubuğuna göre kendisi renklendirir.
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Mahzen")
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            // positioner, Tray* konumlarını simgenin yerini bu çağrıyla öğrenerek hesaplar.
            tauri_plugin_positioner::on_tray_event(app, &event);

            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state,
                rect,
                ..
            } = event
                && button_state == platform::TRAY_TOGGLE_STATE
            {
                panel::toggle(app, &rect);
            }
        })
        .build(app)?;
    Ok(())
}
