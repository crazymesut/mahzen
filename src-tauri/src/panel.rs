//! Menü çubuğu simgesinin altında açılan panel penceresi.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize,
    Rect, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_positioner::{Position, WindowExt};

use crate::platform;

const LABEL: &str = "panel";

/// Mantıksal piksel; tasarımdaki panel ölçüleri.
const WIDTH: f64 = 400.0;
const CORNER_RADIUS: f64 = 14.0;
/// Arayüz ilk ölçümünü bildirene kadarki geçici yükseklik (pencere o sırada gizlidir).
const INITIAL_HEIGHT: f64 = 240.0;
const MIN_HEIGHT: f64 = 80.0;
const MAX_HEIGHT: f64 = 900.0;
/// Panel ile menü çubuğu arasındaki boşluk.
const TRAY_GAP: f64 = 8.0;
/// Panel ile ekranın yan kenarları arasında kalması gereken en az boşluk.
const SCREEN_MARGIN: f64 = 8.0;

/// Panel açıkken simgeye tıklamak önce odağı düşürüp paneli gizler, tıklama olayı
/// hemen ardından gelir. Bu süre içindeki tıklama paneli yeniden açmaz.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct PanelState {
    glass: AtomicBool,
    /// Panelin odağını yitirdiği için en son ne zaman gizlendiği.
    blurred_at: Mutex<Option<Instant>>,
}

impl PanelState {
    fn mark_blurred(&self, now: Instant) {
        if let Ok(mut blurred_at) = self.blurred_at.lock() {
            *blurred_at = Some(now);
        }
    }

    fn blurred_at(&self) -> Option<Instant> {
        self.blurred_at
            .lock()
            .ok()
            .and_then(|blurred_at| *blurred_at)
    }
}

/// Paneli gizli olarak oluşturur; simgeye tıklanınca [`toggle`] ile gösterilir.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Mahzen")
        .inner_size(WIDTH, INITIAL_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Panel, kullanıcı hangi masaüstündeyse orada açılsın.
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()?;

    let glass = platform::apply_panel_effect(&window, CORNER_RADIUS);
    app.state::<PanelState>()
        .glass
        .store(glass, Ordering::Relaxed);

    let app = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => hide_on_blur(&app),
        // Panel hiç yok edilmez; kapatma isteği (ör. ⌘W) yalnızca gizler.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&app);
        }
        _ => {}
    });
    Ok(())
}

/// Simgeye tıklanınca paneli açar ya da kapatır. `tray`, simgenin ekrandaki yeridir.
pub fn toggle(app: &AppHandle, tray: &Rect) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    let blurred_at = app.state::<PanelState>().blurred_at();
    if closed_by_this_click(blurred_at, Instant::now()) {
        return;
    }

    if let Err(error) = place_below_tray(&window, tray) {
        eprintln!("Panel simgenin altına yerleştirilemedi: {error}");
    }
    if let Err(error) = window.show().and_then(|()| window.set_focus()) {
        eprintln!("Panel gösterilemedi: {error}");
    }
}

fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(error) = window.hide()
    {
        eprintln!("Panel gizlenemedi: {error}");
    }
}

/// Panelin dışına tıklanınca (odak başka yere geçince) paneli gizler.
fn hide_on_blur(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // Geliştirirken web denetçisine tıklamak paneli kapatmasın.
    #[cfg(debug_assertions)]
    {
        if window.is_devtools_open() {
            return;
        }
    }
    // Kendi `hide` çağrımız da odağı düşürür; yalnızca görünür paneli kapatan
    // odak kaybı "bu tıklama kapattı" sayılır.
    if window.is_visible().unwrap_or(false) {
        app.state::<PanelState>().mark_blurred(Instant::now());
        hide(app);
    }
}

fn place_below_tray(window: &WebviewWindow, tray: &Rect) -> tauri::Result<()> {
    let screens: Vec<Screen> = window
        .available_monitors()?
        .iter()
        .map(Screen::from_monitor)
        .collect();
    match panel_origin(tray.into(), &screens) {
        // Mantıksal konum: macOS pencereleri mantıksal koordinatla yerleştirir; fiziksel
        // konum verilirse pencerenin o anki ekranının ölçeğiyle bölünür ve panel başka
        // ölçekli bir ekrana geçerken yanlış yere düşer.
        Some(origin) => window.set_position(origin),
        // Simge hiçbir ekranla eşleşmediyse positioner'ın yalın ortalamasına bırak.
        None => window.move_window(Position::TrayBottomCenter),
    }
}

/// Simgenin tepsi olayında bildirilen yeri. Birim "fiziksel" pikseldir: simgenin
/// bulunduğu ekranın ölçeğiyle çarpılmış mantıksal konum.
#[derive(Debug, Clone, Copy)]
struct TrayRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<&Rect> for TrayRect {
    fn from(rect: &Rect) -> Self {
        // Değerler zaten fiziksel; 1.0 ölçeği yalnızca türü açar, sayıyı değiştirmez.
        let position: PhysicalPosition<f64> = rect.position.to_physical(1.0);
        let size: PhysicalSize<f64> = rect.size.to_physical(1.0);
        Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        }
    }
}

/// Bir ekranın yerleşim için gereken ölçüleri, mantıksal pikselle.
#[derive(Debug, Clone, Copy)]
struct Screen {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// Menü çubuğunun bittiği, pencerelere ayrılan alanın başladığı satır.
    work_area_top: f64,
    scale: f64,
}

impl Screen {
    fn from_monitor(monitor: &Monitor) -> Self {
        let scale = monitor.scale_factor();
        let position = monitor.position().to_logical::<f64>(scale);
        let size = monitor.size().to_logical::<f64>(scale);
        Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
            work_area_top: f64::from(monitor.work_area().position.y) / scale,
            scale,
        }
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    /// Simge bu ekranda olsaydı yüksekliği menü çubuğununkine ne kadar uzak düşerdi?
    fn menu_bar_mismatch(&self, tray: TrayRect) -> f64 {
        let menu_bar_height = self.work_area_top - self.y;
        (tray.height / self.scale - menu_bar_height).abs()
    }
}

/// Panelin sol üst köşesini mantıksal pikselle hesaplar: simgenin bulunduğu ekranda,
/// menü çubuğunun hemen altında, yatayda simgeye ortalı ve ekran kenar boşluklarının
/// içinde. Simge hiçbir ekrana düşmüyorsa `None` döner.
///
/// Simgenin konumu, bulunduğu ekranın ölçeğiyle çarpılmış gelir ama hangi ekran olduğu
/// söylenmez. Bu yüzden her ekranın ölçeği denenir; farklı ölçekli iki ekran da
/// tutuyorsa simge yüksekliği menü çubuğuna en çok uyan ekran seçilir.
fn panel_origin(tray: TrayRect, screens: &[Screen]) -> Option<LogicalPosition<f64>> {
    let center_x = tray.x + tray.width / 2.0;
    let center_y = tray.y + tray.height / 2.0;
    let screen = screens
        .iter()
        .filter(|screen| screen.contains(center_x / screen.scale, center_y / screen.scale))
        .min_by(|a, b| {
            a.menu_bar_mismatch(tray)
                .total_cmp(&b.menu_bar_mismatch(tray))
        })?;

    let min_x = screen.x + SCREEN_MARGIN;
    let max_x = screen.x + screen.width - WIDTH - SCREEN_MARGIN;
    // Ekran panelden darsa sol kenara yasla.
    let x = if max_x < min_x {
        min_x
    } else {
        (center_x / screen.scale - WIDTH / 2.0).clamp(min_x, max_x)
    };
    // Simgenin bildirdiği dikdörtgen menü çubuğundan kısa olabilir; panel her durumda
    // çubuğun altında kalmalı.
    let tray_bottom = (tray.y + tray.height) / screen.scale;
    let y = tray_bottom.max(screen.work_area_top) + TRAY_GAP;
    Some(LogicalPosition::new(x.round(), y.round()))
}

fn closed_by_this_click(blurred_at: Option<Instant>, now: Instant) -> bool {
    blurred_at.is_some_and(|at| now.saturating_duration_since(at) < REOPEN_GUARD)
}

fn clamp_height(height: f64) -> f64 {
    if height.is_finite() {
        height.clamp(MIN_HEIGHT, MAX_HEIGHT)
    } else {
        INITIAL_HEIGHT
    }
}

/// Panelin arkasında cam malzeme var mı? Arayüz yüzeylerini buna göre saydamlaştırır.
#[tauri::command]
pub fn panel_glass(state: State<'_, PanelState>) -> bool {
    state.glass.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn panel_hide(app: AppHandle) {
    hide(&app);
}

/// Pencereyi arayüzün ölçtüğü içerik yüksekliğine getirir (mantıksal piksel).
#[tauri::command]
pub fn panel_resize(app: AppHandle, height: f64) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    window.set_size(LogicalSize::new(WIDTH, clamp_height(height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2x ölçekli, 1728×1117 pt, menü çubuğu 33 pt olan çentikli dizüstü ekranı.
    const LAPTOP: Screen = Screen {
        x: 0.0,
        y: 0.0,
        width: 1728.0,
        height: 1117.0,
        work_area_top: 33.0,
        scale: 2.0,
    };

    /// Dizüstünün sağına dizilmiş 1x ölçekli 1920×1080 harici ekran; menü çubuğu 24 pt.
    const EXTERNAL: Screen = Screen {
        x: 1728.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
        work_area_top: 24.0,
        scale: 1.0,
    };

    /// Dizüstü ekranında, x = 1136 pt'de duran 38 pt genişliğinde simge.
    const LAPTOP_TRAY: TrayRect = TrayRect {
        x: 2272.0,
        y: 0.0,
        width: 76.0,
        height: 66.0,
    };

    fn origin(tray: TrayRect, screens: &[Screen]) -> (f64, f64) {
        let position = panel_origin(tray, screens).expect("simge bir ekrana düşmeli");
        (position.x, position.y)
    }

    #[test]
    fn panel_is_centered_under_the_icon_below_the_menu_bar() {
        // Simgenin ortası 1155 pt; panel 400 pt genişliğinde.
        assert_eq!(origin(LAPTOP_TRAY, &[LAPTOP]), (955.0, 33.0 + 8.0));
    }

    #[test]
    fn panel_clears_the_menu_bar_when_the_tray_rect_is_shorter() {
        let short = TrayRect {
            height: 50.0,
            ..LAPTOP_TRAY
        };
        assert_eq!(origin(short, &[LAPTOP]).1, 33.0 + 8.0);
    }

    #[test]
    fn panel_keeps_a_margin_from_the_right_edge() {
        // Simge ekranın sağ ucunda: ortalanmış panel ekrandan taşardı.
        let tray = TrayRect {
            x: 3380.0,
            ..LAPTOP_TRAY
        };
        assert_eq!(origin(tray, &[LAPTOP]).0, 1728.0 - 400.0 - 8.0);
    }

    #[test]
    fn panel_keeps_a_margin_from_the_left_edge() {
        let tray = TrayRect {
            x: 0.0,
            ..LAPTOP_TRAY
        };
        assert_eq!(origin(tray, &[LAPTOP]).0, 8.0);
    }

    #[test]
    fn panel_hugs_the_left_edge_when_the_screen_is_too_narrow() {
        let narrow = Screen {
            width: 300.0,
            ..EXTERNAL
        };
        let tray = TrayRect {
            x: 1800.0,
            y: 0.0,
            width: 38.0,
            height: 24.0,
        };
        assert_eq!(origin(tray, &[narrow]).0, 1728.0 + 8.0);
    }

    #[test]
    fn icon_on_the_laptop_is_not_mistaken_for_the_external_screen() {
        // Fiziksel 2310 px, 1x ölçekle okununca harici ekranın (1728..3648) içine de düşer.
        assert_eq!(origin(LAPTOP_TRAY, &[EXTERNAL, LAPTOP]), (955.0, 41.0));
    }

    #[test]
    fn icon_on_the_external_screen_is_not_mistaken_for_the_laptop() {
        // Harici ekranda x = 3228 pt'deki simge; 2x ölçekle okununca dizüstüne de düşer.
        let tray = TrayRect {
            x: 3228.0,
            y: 0.0,
            width: 38.0,
            height: 24.0,
        };
        assert_eq!(origin(tray, &[LAPTOP, EXTERNAL]), (3047.0, 24.0 + 8.0));
    }

    #[test]
    fn panel_follows_an_external_screen_arranged_above() {
        let above = Screen {
            x: 0.0,
            y: -1080.0,
            work_area_top: -1056.0,
            ..EXTERNAL
        };
        let tray = TrayRect {
            x: 1500.0,
            y: -1080.0,
            width: 38.0,
            height: 24.0,
        };
        assert_eq!(origin(tray, &[LAPTOP, above]), (1319.0, -1056.0 + 8.0));
    }

    #[test]
    fn icon_outside_every_screen_has_no_origin() {
        let tray = TrayRect {
            x: 9000.0,
            ..LAPTOP_TRAY
        };
        assert!(panel_origin(tray, &[LAPTOP]).is_none());
    }

    #[test]
    fn click_right_after_blur_does_not_reopen() {
        let blurred = Instant::now();
        assert!(closed_by_this_click(
            Some(blurred),
            blurred + Duration::from_millis(40)
        ));
    }

    #[test]
    fn later_click_reopens() {
        let blurred = Instant::now();
        assert!(!closed_by_this_click(Some(blurred), blurred + REOPEN_GUARD));
        assert!(!closed_by_this_click(
            Some(blurred),
            blurred + Duration::from_secs(5)
        ));
    }

    #[test]
    fn click_opens_when_panel_was_never_blurred() {
        assert!(!closed_by_this_click(None, Instant::now()));
    }

    #[test]
    fn height_is_clamped_to_sane_bounds() {
        assert_eq!(clamp_height(300.0), 300.0);
        assert_eq!(clamp_height(4.0), MIN_HEIGHT);
        assert_eq!(clamp_height(5000.0), MAX_HEIGHT);
        assert_eq!(clamp_height(f64::NAN), INITIAL_HEIGHT);
        assert_eq!(clamp_height(f64::INFINITY), INITIAL_HEIGHT);
    }
}
