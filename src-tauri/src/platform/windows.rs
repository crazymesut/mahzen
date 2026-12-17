// Windows desteği Aşama 10'da doldurulacak (named pipe, Mica, Windows Terminal).

use tauri::tray::MouseButtonState;
use tauri::{App, WebviewWindow};

/// Windows'ta tepsi simgeleri fare düğmesi bırakılınca tepki verir.
pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Up;

pub fn configure_app(_app: &mut App) {}

pub fn apply_panel_effect(_window: &WebviewWindow, _corner_radius: f64) -> bool {
    false
}
