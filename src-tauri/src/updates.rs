//! New Mahzen releases: looks for them on GitHub now and then, tells the user, and
//! installs one when asked. Releases are signed; the updater refuses a download
//! whose signature does not match the public key in `tauri.conf.json`.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Notify;

use crate::error::{AppError, AppResult};
use crate::i18n::t;
use crate::settings::SettingsStore;

/// The first look waits a little so it does not slow down the start.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(20);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// How often the download progress is sent to the windows.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

/// Payload: `Option<UpdateInfo>`, `null` when Mahzen is up to date.
const AVAILABLE_EVENT: &str = "update:available";
const PROGRESS_EVENT: &str = "update:progress";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// Release notes, as written on the GitHub release.
    pub notes: Option<String>,
    /// The running copy came from a package the updater can replace. A copy started
    /// from a build folder can only point to the download page.
    pub can_install: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

#[derive(Default)]
pub struct Updates {
    pending: Mutex<Option<Update>>,
    /// The version the user was last notified about, so each version notifies once.
    notified: Mutex<Option<String>>,
    /// Held while an update downloads and installs.
    installing: tokio::sync::Mutex<()>,
    wake: Notify,
}

impl Updates {
    pub fn pending(&self) -> Option<UpdateInfo> {
        self.pending
            .lock()
            .ok()
            .and_then(|pending| pending.as_ref().map(info))
    }

    /// Asks the background check to run now, e.g. after it was turned on.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    fn set_pending(&self, update: Option<Update>) {
        if let Ok(mut pending) = self.pending.lock() {
            *pending = update;
        }
    }

    /// True the first time it sees `version`.
    fn first_notice(&self, version: &str) -> bool {
        let Ok(mut notified) = self.notified.lock() else {
            return false;
        };
        if notified.as_deref() == Some(version) {
            return false;
        }
        *notified = Some(version.to_string());
        true
    }
}

fn info(update: &Update) -> UpdateInfo {
    UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update
            .body
            .as_ref()
            .map(|notes| notes.trim().to_string())
            .filter(|notes| !notes.is_empty()),
        can_install: tauri::utils::platform::bundle_type().is_some(),
    }
}

/// Checks shortly after the start and then every few hours, while the setting is on.
pub fn spawn_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_DELAY).await;
        loop {
            if app.state::<SettingsStore>().get().check_updates
                && let Err(error) = check(&app).await
            {
                eprintln!("{error}");
            }
            let updates = app.state::<Updates>();
            tokio::select! {
                () = tokio::time::sleep(CHECK_INTERVAL) => {}
                () = updates.wake.notified() => {}
            }
        }
    });
}

/// Asks GitHub for the latest release and tells every window what it found.
async fn check(app: &AppHandle) -> AppResult<Option<UpdateInfo>> {
    let failed = |error: tauri_plugin_updater::Error| {
        AppError::t("error.update.check", &[("reason", &error.to_string())])
    };
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?;
    let found = update.as_ref().map(info);
    app.state::<Updates>().set_pending(update);
    let _ = app.emit(AVAILABLE_EVENT, &found);
    if let Some(found) = &found
        && app.state::<Updates>().first_notice(&found.version)
    {
        notify(app, &found.version);
    }
    Ok(found)
}

fn notify(app: &AppHandle, version: &str) {
    let shown = app
        .notification()
        .builder()
        .title(t("notify.update.title", &[("version", version)]))
        .body(t("notify.update.body", &[]))
        .show();
    if let Err(error) = shown {
        eprintln!("Could not show the update notification: {error}");
    }
}

/// The update found by the last check, if any.
#[tauri::command]
pub fn update_status(app: AppHandle) -> Option<UpdateInfo> {
    app.state::<Updates>().pending()
}

/// Checks right away (the "Check now" button), whatever the setting says.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> AppResult<Option<UpdateInfo>> {
    check(&app).await
}

/// Downloads and installs the pending update, then restarts Mahzen.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> AppResult<()> {
    let updates = app.state::<Updates>();
    let Ok(_installing) = updates.installing.try_lock() else {
        return Err(AppError::t("error.update.busy", &[]));
    };
    let update = updates
        .pending
        .lock()
        .ok()
        .and_then(|pending| pending.clone())
        .ok_or_else(|| AppError::t("error.update.none", &[]))?;

    let mut downloaded: u64 = 0;
    let mut last_sent = Instant::now() - PROGRESS_INTERVAL;
    let progress_app = app.clone();
    let finished_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                if last_sent.elapsed() >= PROGRESS_INTERVAL {
                    last_sent = Instant::now();
                    let _ = progress_app.emit(PROGRESS_EVENT, Progress { downloaded, total });
                }
            },
            move || {
                let _ = finished_app.emit(
                    PROGRESS_EVENT,
                    Progress {
                        downloaded: 1,
                        total: Some(1),
                    },
                );
            },
        )
        .await
        .map_err(|error| AppError::t("error.update.install", &[("reason", &error.to_string())]))?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_version_notifies_once() {
        let updates = Updates::default();
        assert!(updates.first_notice("0.2.0"));
        assert!(!updates.first_notice("0.2.0"));
        assert!(updates.first_notice("0.3.0"));
    }
}
