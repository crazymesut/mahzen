//! Exec: opens `docker exec -it <container> <shell>` in the user's terminal app.

use tauri::{AppHandle, Manager};

use crate::containers::Live;
use crate::engine::Engine;
use crate::error::{AppError, AppResult};
use crate::platform;
use crate::settings::{SettingsStore, Shell};

/// Tries bash first and falls back to sh, inside the container.
const AUTO_SHELL: &str = "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi";

pub fn shell_args(shell: Shell) -> Vec<String> {
    match shell {
        Shell::Auto => vec!["sh".into(), "-c".into(), AUTO_SHELL.into()],
        Shell::Sh => vec!["sh".into()],
        Shell::Bash => vec!["bash".into()],
        Shell::Zsh => vec!["zsh".into()],
    }
}

pub fn exec_args(container: &str, shell: Shell) -> Vec<String> {
    let mut args = vec![
        "docker".to_string(),
        "exec".into(),
        "-it".into(),
        container.into(),
    ];
    args.extend(shell_args(shell));
    args
}

#[tauri::command]
pub async fn exec_open(app: AppHandle, id: String) -> AppResult<()> {
    let container = app
        .state::<Live>()
        .list()
        .find(&id)
        .cloned()
        .ok_or_else(|| AppError::t("error.container.missing", &[]))?;
    if !container.running {
        return Err(AppError::t(
            "error.exec.notRunning",
            &[("name", &container.name)],
        ));
    }
    let engine = app.state::<Engine>();
    let host = engine
        .connection()
        .map(|c| c.host)
        .ok_or_else(AppError::engine_off)?;
    let env = engine.env().clone();
    if platform::find_binary("docker", &env.search_dirs()).is_none() {
        return Err(AppError::t("error.exec.noDocker", &[]));
    }
    let settings = app.state::<SettingsStore>().get();
    let args = exec_args(&container.name, settings.shell);
    tauri::async_runtime::spawn_blocking(move || {
        platform::open_terminal(&settings.terminal, &args, Some(&host), &env)
    })
    .await
    .map_err(|e| AppError::new(e.to_string()))?
    .map_err(AppError::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_shell_prefers_bash() {
        let args = exec_args("divan-app-1", Shell::Auto);
        assert_eq!(&args[..4], ["docker", "exec", "-it", "divan-app-1"]);
        assert_eq!(args[4..6], ["sh", "-c"]);
        assert!(args[6].contains("exec bash"));
    }

    #[test]
    fn a_fixed_shell_is_used_as_is() {
        assert_eq!(exec_args("db", Shell::Zsh)[4..], ["zsh"]);
    }
}
