use tauri::tray::MouseButtonState;
use tauri::{ActivationPolicy, App, WebviewWindow};
use window_vibrancy::{NSVisualEffectMaterial, NSVisualEffectState, apply_vibrancy};

/// Menü çubuğu öğeleri fare düğmesine basıldığı anda açılır, bırakılması beklenmez.
pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Down;

/// Uygulamayı Dock'ta ve uygulama değiştiricide görünmeyen bir menü çubuğu
/// uygulaması yapar. Paketlenmiş uygulamada aynı işi `Info.plist` içindeki
/// `LSUIElement` görür; bu çağrı `cargo tauri dev` ile paketsiz çalışırken de
/// Dock'u boş tutar.
pub fn configure_app(app: &mut App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
}

/// Panelin arkasına sistemin bulanık cam malzemesini (`NSVisualEffectView`) yerleştirir.
/// Efekt uygulandıysa `true` döner; arayüz yüzeylerini ancak o zaman saydamlaştırır.
pub fn apply_panel_effect(window: &WebviewWindow, corner_radius: f64) -> bool {
    let applied = apply_vibrancy(
        window,
        NSVisualEffectMaterial::Popover,
        // Panel odakta olmasa da malzeme soluklaşmasın.
        Some(NSVisualEffectState::Active),
        Some(corner_radius),
    );
    if let Err(error) = &applied {
        eprintln!("Cam görünümü uygulanamadı, panel opak çizilecek: {error}");
    }
    applied.is_ok()
}
