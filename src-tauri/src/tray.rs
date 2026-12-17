//! The menu bar (system tray) icon.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::containers::Live;
use crate::i18n::t;
use crate::settings::SettingsStore;
use crate::{panel, platform};

const ID: &str = "mahzen";
const MENU_OPEN: &str = "open";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(ID)
        // A template image: macOS tints it for light and dark menu bars.
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Mahzen")
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            // positioner learns where the icon is from this call.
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
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => panel::toggle_without_tray(app),
            MENU_SETTINGS => {
                let _ = crate::views::settings_open(app.clone());
            }
            MENU_QUIT => app.exit(0),
            _ => {}
        });
    // Where tray clicks never arrive (most Linux desktops), a menu opens the panel.
    if !platform::TRAY_CLICK_OPENS_PANEL {
        builder = builder.menu(&menu(app)?).show_menu_on_left_click(true);
    }
    builder.build(app)?;
    Ok(())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, MENU_OPEN, t("tray.open", &[]), true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                MENU_SETTINGS,
                t("tray.settings", &[]),
                true,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, MENU_QUIT, t("tray.quit", &[]), true, None::<&str>)?,
        ],
    )
}

/// Shows how many containers run, next to the icon when the setting allows it and
/// always in the tooltip.
pub fn show_running(app: &AppHandle, running: usize) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    let show_count = app.state::<SettingsStore>().get().show_running_count;
    let title = (show_count && running > 0).then(|| running.to_string());
    let _ = tray.set_title(title);
    let tooltip = format!(
        "Mahzen · {}",
        t("tray.running", &[("count", &running.to_string())])
    );
    let _ = tray.set_tooltip(Some(tooltip));
}

/// Re-applies settings and language to the tray.
pub fn refresh(app: &AppHandle) {
    show_running(app, app.state::<Live>().list().running);
    if !platform::TRAY_CLICK_OPENS_PANEL
        && let Some(tray) = app.tray_by_id(ID)
        && let Ok(menu) = menu(app)
    {
        let _ = tray.set_menu(Some(menu));
    }
}
