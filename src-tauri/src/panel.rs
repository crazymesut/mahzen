//! The panel window that opens under the menu bar icon.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize,
    Rect, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_positioner::{Position, WindowExt};

use crate::engine::Engine;
use crate::platform;

const LABEL: &str = "panel";

/// Logical pixels; the panel size from the design.
const WIDTH: f64 = 400.0;
const CORNER_RADIUS: f64 = 14.0;
/// Height until the UI reports its first measurement (the window is hidden then).
const INITIAL_HEIGHT: f64 = 240.0;
const MIN_HEIGHT: f64 = 80.0;
const MAX_HEIGHT: f64 = 900.0;
/// Gap between the panel and the menu bar.
const TRAY_GAP: f64 = 8.0;
/// Minimum gap between the panel and the screen edges.
const SCREEN_MARGIN: f64 = 8.0;

/// Clicking the icon while the panel is open first blurs and hides the panel; the
/// click event follows right after. A click within this time does not reopen it.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct PanelState {
    glass: AtomicBool,
    /// When the panel was last hidden because it lost focus.
    blurred_at: Mutex<Option<Instant>>,
    /// Where the icon was at the last click; the shortcut opens the panel there too.
    last_tray: Mutex<Option<Rect>>,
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

/// Creates the panel hidden; [`toggle`] shows it when the icon is clicked.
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
        // Open on whichever desktop (Space) the user is on.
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
        // The panel is never destroyed; a close request (e.g. ⌘W) only hides it.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&app);
        }
        _ => {}
    });
    Ok(())
}

pub fn has_glass(app: &AppHandle) -> bool {
    app.state::<PanelState>().glass.load(Ordering::Relaxed)
}

/// Opens or closes the panel on an icon click. `tray` is where the icon is on screen.
pub fn toggle(app: &AppHandle, tray: &Rect) {
    if let Ok(mut last) = app.state::<PanelState>().last_tray.lock() {
        *last = Some(*tray);
    }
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
    if let Err(error) = place_near_tray(&window, tray) {
        eprintln!("Could not place the panel under the icon: {error}");
    }
    show(&window);
}

/// Opens or closes the panel from the shortcut or the tray menu, where no click
/// position is known: at the icon's last known place, else the top-right corner.
pub fn toggle_without_tray(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    let last = app
        .state::<PanelState>()
        .last_tray
        .lock()
        .ok()
        .and_then(|l| *l);
    let placed = match last {
        Some(tray) => place_near_tray(&window, &tray),
        None => place_in_corner(&window),
    };
    if let Err(error) = placed {
        eprintln!("Could not place the panel: {error}");
    }
    show(&window);
}

fn show(window: &WebviewWindow) {
    if let Err(error) = window.show().and_then(|()| window.set_focus()) {
        eprintln!("Could not show the panel: {error}");
    }
    // The engine is checked rarely while the panel is closed; check it now.
    window.app_handle().state::<Engine>().wake();
}

/// Whether the panel is on screen; the engine monitor polls faster while it is.
pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .is_some_and(|window| window.is_visible().unwrap_or(false))
}

fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(error) = window.hide()
    {
        eprintln!("Could not hide the panel: {error}");
    }
}

/// Hides the panel when the user clicks elsewhere (focus moves away).
fn hide_on_blur(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // While developing, clicking into the web inspector must not close the panel.
    #[cfg(debug_assertions)]
    {
        if window.is_devtools_open() {
            return;
        }
    }
    // Our own `hide` also drops focus; only a blur that hides a visible panel counts
    // as "this click closed it".
    if window.is_visible().unwrap_or(false) {
        app.state::<PanelState>().mark_blurred(Instant::now());
        hide(app);
    }
}

fn panel_height(window: &WebviewWindow) -> f64 {
    let scale = window.scale_factor().unwrap_or(1.0);
    window
        .inner_size()
        .map(|size| size.to_logical::<f64>(scale).height)
        .unwrap_or(INITIAL_HEIGHT)
}

fn screens(window: &WebviewWindow) -> tauri::Result<Vec<Screen>> {
    Ok(window
        .available_monitors()?
        .iter()
        .map(Screen::from_monitor)
        .collect())
}

fn place_near_tray(window: &WebviewWindow, tray: &Rect) -> tauri::Result<()> {
    match panel_origin(tray.into(), &screens(window)?, panel_height(window)) {
        // A logical position: macOS places windows in logical coordinates. A physical
        // one is divided by the scale of the window's current screen, so the panel lands
        // in the wrong place when it moves to a screen with another scale.
        Some(origin) => window.set_position(origin),
        // If the icon matches no screen, fall back to positioner's plain centering.
        None => window.move_window(Position::TrayBottomCenter),
    }
}

fn place_in_corner(window: &WebviewWindow) -> tauri::Result<()> {
    let screen = window
        .primary_monitor()?
        .or(window.current_monitor()?)
        .map(|monitor| Screen::from_monitor(&monitor));
    match screen {
        Some(screen) => window.set_position(corner_origin(&screen)),
        None => window.move_window(Position::TopRight),
    }
}

/// Where the icon is according to the tray event. Units are "physical" pixels: the
/// logical position multiplied by the scale of the icon's screen.
#[derive(Debug, Clone, Copy)]
struct TrayRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<&Rect> for TrayRect {
    fn from(rect: &Rect) -> Self {
        // The values are physical already; a scale of 1.0 only unwraps the type.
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

/// The measurements of a screen needed for placement, in logical pixels.
#[derive(Debug, Clone, Copy)]
struct Screen {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// Where the menu bar ends and the area for windows begins.
    work_area_top: f64,
    /// Where the area for windows ends (above a bottom taskbar).
    work_area_bottom: f64,
    scale: f64,
}

impl Screen {
    fn from_monitor(monitor: &Monitor) -> Self {
        let scale = monitor.scale_factor();
        let position = monitor.position().to_logical::<f64>(scale);
        let size = monitor.size().to_logical::<f64>(scale);
        let work_area = monitor.work_area();
        let work_top = f64::from(work_area.position.y) / scale;
        Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
            work_area_top: work_top,
            work_area_bottom: work_top + f64::from(work_area.size.height) / scale,
            scale,
        }
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    /// If the icon were on this screen, how far would its height be from the menu bar's?
    fn menu_bar_mismatch(&self, tray: TrayRect) -> f64 {
        let menu_bar_height = self.work_area_top - self.y;
        (tray.height / self.scale - menu_bar_height).abs()
    }

    fn clamp_x(&self, x: f64) -> f64 {
        let min_x = self.x + SCREEN_MARGIN;
        let max_x = self.x + self.width - WIDTH - SCREEN_MARGIN;
        // On a screen narrower than the panel, hug the left edge.
        if max_x < min_x {
            min_x
        } else {
            x.clamp(min_x, max_x)
        }
    }
}

/// Computes the panel's top-left corner in logical pixels: on the icon's screen, right
/// below the menu bar, centered on the icon and inside the screen margins. When the
/// icon sits in the lower half of the screen (a Windows taskbar), the panel opens
/// above it instead. Returns `None` if the icon is on no screen.
///
/// The icon position comes multiplied by its screen's scale, but which screen is not
/// said. So every screen's scale is tried; if two screens with different scales both
/// fit, the one whose menu bar height best matches the icon height wins.
fn panel_origin(tray: TrayRect, screens: &[Screen], height: f64) -> Option<LogicalPosition<f64>> {
    let center_x = tray.x + tray.width / 2.0;
    let center_y = tray.y + tray.height / 2.0;
    let screen = screens
        .iter()
        .filter(|screen| screen.contains(center_x / screen.scale, center_y / screen.scale))
        .min_by(|a, b| {
            a.menu_bar_mismatch(tray)
                .total_cmp(&b.menu_bar_mismatch(tray))
        })?;

    let x = screen.clamp_x(center_x / screen.scale - WIDTH / 2.0);
    let tray_top = tray.y / screen.scale;
    let y = if center_y / screen.scale > screen.y + screen.height / 2.0 {
        tray_top.min(screen.work_area_bottom) - TRAY_GAP - height
    } else {
        // The icon rect can be shorter than the menu bar; stay below the bar.
        let tray_bottom = (tray.y + tray.height) / screen.scale;
        tray_bottom.max(screen.work_area_top) + TRAY_GAP
    };
    Some(LogicalPosition::new(x.round(), y.round()))
}

/// Top-right corner of the work area, for when the icon's place is unknown.
fn corner_origin(screen: &Screen) -> LogicalPosition<f64> {
    let x = screen.clamp_x(screen.x + screen.width);
    LogicalPosition::new(x.round(), (screen.work_area_top + TRAY_GAP).round())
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

/// Is there a translucent material behind the panel? The UI adapts its surfaces to it.
#[tauri::command]
pub fn panel_glass(state: State<'_, PanelState>) -> bool {
    state.glass.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn panel_hide(app: AppHandle) {
    hide(&app);
}

/// Sizes the window to the content height the UI measured (logical pixels).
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

    /// A notched laptop screen: 2x scale, 1728×1117 pt, 33 pt menu bar.
    const LAPTOP: Screen = Screen {
        x: 0.0,
        y: 0.0,
        width: 1728.0,
        height: 1117.0,
        work_area_top: 33.0,
        work_area_bottom: 1117.0,
        scale: 2.0,
    };

    /// A 1x 1920×1080 external screen to the right of the laptop; 24 pt menu bar.
    const EXTERNAL: Screen = Screen {
        x: 1728.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
        work_area_top: 24.0,
        work_area_bottom: 1080.0,
        scale: 1.0,
    };

    /// A 38 pt wide icon at x = 1136 pt on the laptop screen.
    const LAPTOP_TRAY: TrayRect = TrayRect {
        x: 2272.0,
        y: 0.0,
        width: 76.0,
        height: 66.0,
    };

    fn origin(tray: TrayRect, screens: &[Screen]) -> (f64, f64) {
        let position = panel_origin(tray, screens, 300.0).expect("the icon must be on a screen");
        (position.x, position.y)
    }

    #[test]
    fn panel_is_centered_under_the_icon_below_the_menu_bar() {
        // The icon center is at 1155 pt; the panel is 400 pt wide.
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
        // The icon is at the far right: a centered panel would overflow the screen.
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
        // Physical 2310 px read at 1x also falls inside the external screen (1728..3648).
        assert_eq!(origin(LAPTOP_TRAY, &[EXTERNAL, LAPTOP]), (955.0, 41.0));
    }

    #[test]
    fn icon_on_the_external_screen_is_not_mistaken_for_the_laptop() {
        // An icon at x = 3228 pt on the external screen; read at 2x it also hits the laptop.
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
            work_area_bottom: 0.0,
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
    fn panel_opens_above_a_bottom_taskbar() {
        let windows = Screen {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            work_area_top: 0.0,
            work_area_bottom: 1032.0,
            scale: 1.0,
        };
        let tray = TrayRect {
            x: 1700.0,
            y: 1040.0,
            width: 24.0,
            height: 40.0,
        };
        assert_eq!(
            origin(tray, &[windows]),
            (1920.0 - 400.0 - 8.0, 1032.0 - 8.0 - 300.0)
        );
    }

    #[test]
    fn corner_placement_uses_the_top_right() {
        let position = corner_origin(&LAPTOP);
        assert_eq!((position.x, position.y), (1728.0 - 400.0 - 8.0, 41.0));
    }

    #[test]
    fn icon_outside_every_screen_has_no_origin() {
        let tray = TrayRect {
            x: 9000.0,
            ..LAPTOP_TRAY
        };
        assert!(panel_origin(tray, &[LAPTOP], 300.0).is_none());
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
