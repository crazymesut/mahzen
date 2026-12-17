// Linux desteği Aşama 10'da doldurulacak (systemctl, terminal uygulamaları).
// Linux'ta cam efekti yok; panel opak çizilir.

use tauri::tray::MouseButtonState;
use tauri::{App, WebviewWindow};

pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Up;

pub fn configure_app(_app: &mut App) {}

pub fn apply_panel_effect(_window: &WebviewWindow, _corner_radius: f64) -> bool {
    false
}
