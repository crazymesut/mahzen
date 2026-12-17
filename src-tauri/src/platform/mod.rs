//! Platforma özgü her şey bu katmanda durur; çekirdek kod yalnızca buradan dışa
//! açılan ortak adları kullanır. Her işletim sistemi aynı adları kendi dosyasında
//! tanımlar ve derlemeye yalnızca hedef sistemin dosyası girer.

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod imp;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

pub use imp::{TRAY_TOGGLE_STATE, apply_panel_effect, configure_app};
