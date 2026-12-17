//! User settings, stored as `settings.json` in the app data folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};
use crate::i18n;

const FILE_NAME: &str = "settings.json";

/// Panel shortcut default: ⌥⌘D on macOS, Ctrl+Alt+D on Windows and Linux.
pub const DEFAULT_SHORTCUT: &str = "CommandOrControl+Alt+D";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Shell {
    /// bash when the container has it, otherwise sh.
    #[default]
    Auto,
    Sh,
    Bash,
    Zsh,
}

/// Start/stop commands the user typed for a provider. A missing field means the
/// provider's default command.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CommandOverride {
    pub start: Option<String>,
    pub stop: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// A locale code such as `tr`, or [`i18n::SYSTEM`] to follow the operating system.
    pub language: String,
    pub launch_at_login: bool,
    pub show_running_count: bool,
    pub notify_on_crash: bool,
    /// Look for a new Mahzen release now and then.
    pub check_updates: bool,
    pub shortcut: String,
    /// Id of the terminal app exec opens in (see the platform layer's list).
    pub terminal: String,
    pub shell: Shell,
    /// The engine provider the user picked; `None` picks the one found automatically.
    pub provider: Option<String>,
    /// Hand-written commands by provider id.
    pub commands: BTreeMap<String, CommandOverride>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: i18n::SYSTEM.into(),
            launch_at_login: false,
            show_running_count: true,
            notify_on_crash: false,
            check_updates: true,
            shortcut: DEFAULT_SHORTCUT.into(),
            terminal: crate::platform::DEFAULT_TERMINAL.into(),
            shell: Shell::Auto,
            provider: None,
            commands: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Turns blank command fields into "use the default" and drops unknown languages.
    pub fn normalized(mut self) -> Self {
        for command in self.commands.values_mut() {
            for field in [&mut command.start, &mut command.stop] {
                if field
                    .as_deref()
                    .is_some_and(|value| value.trim().is_empty())
                {
                    *field = None;
                }
            }
        }
        self.commands
            .retain(|_, command| command.start.is_some() || command.stop.is_some());
        self.shortcut = self.shortcut.trim().to_string();
        if self.language != i18n::SYSTEM && i18n::Locale::from_tag(&self.language).is_none() {
            self.language = i18n::SYSTEM.into();
        }
        self.provider = self.provider.filter(|id| !id.trim().is_empty());
        self
    }

    pub fn command_override(&self, provider: &str) -> CommandOverride {
        self.commands.get(provider).cloned().unwrap_or_default()
    }

    pub fn locale(&self) -> i18n::Locale {
        i18n::Locale::resolve(&self.language)
    }
}

/// The settings and their file; kept in the app state.
pub struct SettingsStore {
    path: Option<PathBuf>,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn load(app: &AppHandle) -> Self {
        let path = app
            .path()
            .app_data_dir()
            .ok()
            .map(|dir| dir.join(FILE_NAME));
        let current = path
            .as_deref()
            .map(read_settings)
            .unwrap_or_default()
            .normalized();
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.current
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default()
    }

    pub fn save(&self, settings: Settings) -> AppResult<Settings> {
        let settings = settings.normalized();
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| AppError::t("error.settings.noDataDir", &[]))?;
        write_settings(path, &settings)?;
        if let Ok(mut current) = self.current.lock() {
            *current = settings.clone();
        }
        Ok(settings)
    }
}

fn read_settings(path: &Path) -> Settings {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_settings(&text).unwrap_or_else(|error| {
            eprintln!(
                "Settings file is unreadable, using defaults ({}): {error}",
                path.display()
            );
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

fn parse_settings(text: &str) -> serde_json::Result<Settings> {
    serde_json::from_str(text)
}

fn write_settings(path: &Path, settings: &Settings) -> AppResult<()> {
    let fail = |error: &dyn std::fmt::Display| {
        AppError::t(
            "error.settings.write",
            &[
                ("path", &path.display().to_string()),
                ("reason", &error.to_string()),
            ],
        )
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| fail(&error))?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|error| fail(&error))?;
    // Write to a temporary file first and then move it, so a crash mid-write
    // cannot corrupt the previous settings.
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, json).map_err(|error| fail(&error))?;
    std::fs::rename(&temp, path).map_err(|error| fail(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let settings = parse_settings(r#"{"notifyOnCrash": true}"#).unwrap();
        assert!(settings.notify_on_crash);
        assert!(settings.show_running_count);
        assert!(settings.check_updates);
        assert_eq!(settings.shortcut, DEFAULT_SHORTCUT);
        assert_eq!(settings.shell, Shell::Auto);
        assert_eq!(settings.language, i18n::SYSTEM);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let settings = parse_settings(r#"{"oldField": 1, "shell": "bash"}"#).unwrap();
        assert_eq!(settings.shell, Shell::Bash);
    }

    #[test]
    fn unsupported_languages_follow_the_system() {
        let settings = Settings {
            language: "xx".into(),
            ..Settings::default()
        };
        assert_eq!(settings.normalized().language, i18n::SYSTEM);
    }

    #[test]
    fn blank_commands_mean_use_the_default() {
        let mut settings = Settings::default();
        settings.commands.insert(
            "colima".into(),
            CommandOverride {
                start: Some("  ".into()),
                stop: Some("colima stop --force".into()),
            },
        );
        settings.commands.insert(
            "orbstack".into(),
            CommandOverride {
                start: Some(String::new()),
                stop: None,
            },
        );
        let settings = settings.normalized();
        let colima = settings.command_override("colima");
        assert_eq!(colima.start, None);
        assert_eq!(colima.stop.as_deref(), Some("colima stop --force"));
        assert!(!settings.commands.contains_key("orbstack"));
    }

    #[test]
    fn settings_survive_a_save_and_load() {
        let dir = std::env::temp_dir().join(format!("mahzen-test-{}", std::process::id()));
        let path = dir.join(FILE_NAME);
        let settings = Settings {
            launch_at_login: true,
            language: "tr".into(),
            shell: Shell::Zsh,
            terminal: "iterm".into(),
            provider: Some("colima".into()),
            ..Settings::default()
        };
        write_settings(&path, &settings).unwrap();
        assert_eq!(read_settings(&path), settings);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let dir = std::env::temp_dir().join(format!("mahzen-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(read_settings(&path), Settings::default());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
