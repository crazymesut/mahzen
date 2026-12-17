//! Mahzen: Docker motorunu ve konteynerleri menü çubuğundan yöneten uygulama.

mod panel;
mod platform;
mod tray;

use tauri::AppHandle;

#[tauri::command]
fn app_quit(app: AppHandle) {
    app.exit(0);
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_positioner::init())
        .manage(panel::PanelState::default())
        .invoke_handler(tauri::generate_handler![
            app_quit,
            panel::panel_glass,
            panel::panel_hide,
            panel::panel_resize,
        ])
        .setup(|app| {
            platform::configure_app(app);
            panel::create(app.handle())?;
            tray::create(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Mahzen başlatılamadı");
}
