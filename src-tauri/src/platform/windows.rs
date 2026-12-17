//! Windows: named pipe, Docker Desktop and Rancher Desktop; Windows Terminal; Mica.

use std::path::PathBuf;

use tauri::tray::MouseButtonState;

use super::{Env, Probe, ProviderSpec, SocketCandidate, TerminalSpec};

/// Tray icons on Windows react when the mouse button is released.
pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Up;
pub const TRAY_CLICK_OPENS_PANEL: bool = true;

pub const DEFAULT_TERMINAL: &str = "wt";
pub const TERMINALS: &[TerminalSpec] = &[
    TerminalSpec {
        id: "wt",
        name: "Windows Terminal",
    },
    TerminalSpec {
        id: "cmd",
        name: "Command Prompt",
    },
];

const DOCKER_PIPE: &str = "npipe:////./pipe/docker_engine";

pub fn socket_candidates(_env: &Env) -> Vec<SocketCandidate> {
    vec![SocketCandidate::new("Docker Engine", DOCKER_PIPE)]
}

fn program_files(env: &Env) -> PathBuf {
    env.program_files
        .clone()
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

pub fn providers(env: &Env) -> Vec<ProviderSpec> {
    let docker_desktop = program_files(env).join(r"Docker\Docker\Docker Desktop.exe");
    let rancher = env
        .local_app_data
        .as_ref()
        .map(|dir| dir.join(r"Programs\Rancher Desktop\Rancher Desktop.exe"));
    let mut rancher_probes = vec![Probe::Binary("rdctl")];
    rancher_probes.extend(rancher.map(Probe::Path));
    vec![
        ProviderSpec {
            id: "docker-desktop",
            name: "Docker Desktop",
            host: DOCKER_PIPE.into(),
            start: format!(r#"start "" "{}""#, docker_desktop.display()),
            stop: "docker desktop stop".into(),
            probes: vec![Probe::Path(docker_desktop)],
        },
        ProviderSpec {
            id: "rancher-desktop",
            name: "Rancher Desktop",
            host: DOCKER_PIPE.into(),
            start: "rdctl start".into(),
            stop: "rdctl shutdown".into(),
            probes: rancher_probes,
        },
    ]
}

pub fn extra_bin_dirs(env: &Env) -> Vec<PathBuf> {
    let mut dirs = vec![program_files(env).join(r"Docker\Docker\resources\bin")];
    if let Some(local) = &env.local_app_data {
        dirs.push(local.join(r"Programs\Rancher Desktop\resources\resources\win32\bin"));
    }
    dirs
}

pub fn binary_names(name: &str) -> Vec<String> {
    vec![
        format!("{name}.exe"),
        format!("{name}.cmd"),
        name.to_string(),
    ]
}

pub fn shell_process(command: &str) -> tokio::process::Command {
    let mut process = tokio::process::Command::new("cmd");
    process.arg("/C").raw_arg_compat(command);
    #[cfg(target_os = "windows")]
    {
        // Do not flash a console window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        process.creation_flags(CREATE_NO_WINDOW);
    }
    process
}

/// Passes the `cmd /C` argument verbatim on Windows (without re-quoting).
trait RawArgCompat {
    fn raw_arg_compat(&mut self, arg: &str) -> &mut Self;
}

impl RawArgCompat for tokio::process::Command {
    #[cfg(target_os = "windows")]
    fn raw_arg_compat(&mut self, arg: &str) -> &mut Self {
        self.raw_arg(arg)
    }

    #[cfg(not(target_os = "windows"))]
    fn raw_arg_compat(&mut self, arg: &str) -> &mut Self {
        self.arg(arg)
    }
}

/// Quotes a value safely for a `cmd.exe` command line.
fn cmd_quote(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=@+,".contains(c))
    {
        return value.to_string();
    }
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// The `.cmd` script the terminal runs on Windows.
fn exec_script(args: &[String], docker_host: Option<&str>, env: &Env) -> String {
    let mut script = String::from("@echo off\r\nrem Created by Mahzen.\r\nchcp 65001 >nul\r\n");
    script.push_str(&format!(
        "set \"PATH={}\"\r\n",
        env.command_path().to_string_lossy()
    ));
    if let Some(host) = docker_host {
        script.push_str(&format!("set \"DOCKER_HOST={host}\"\r\n"));
    }
    let command = args
        .iter()
        .map(|arg| cmd_quote(arg))
        .collect::<Vec<_>>()
        .join(" ");
    script.push_str(&format!("{command}\r\n"));
    // The script deletes itself after running.
    script.push_str("(goto) 2>nul & del \"%~f0\"\r\n");
    script
}

#[cfg(target_os = "windows")]
pub use glue::*;

#[cfg(target_os = "windows")]
mod glue {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use tauri::{App, WebviewWindow};
    use window_vibrancy::apply_mica;

    use super::super::{Env, terminal_error, write_temp_script};
    use super::exec_script;

    pub fn configure_app(_app: &mut App) {}

    pub fn apply_panel_effect(window: &WebviewWindow, _corner_radius: f64) -> bool {
        match apply_mica(window, None) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("Could not apply Mica, drawing the panel opaque: {error}");
                false
            }
        }
    }

    pub fn open_terminal(
        terminal: &str,
        args: &[String],
        docker_host: Option<&str>,
        env: &Env,
    ) -> Result<(), String> {
        let script = write_temp_script(&exec_script(args, docker_host, env), "cmd")?;
        let script = script.to_string_lossy().into_owned();
        if terminal == "wt" {
            let spawned = Command::new("wt.exe")
                .args([
                    "-w", "new", "new-tab", "--title", "Mahzen", "cmd", "/k", &script,
                ])
                .spawn();
            if spawned.is_ok() {
                return Ok(());
            }
        }
        Command::new("cmd")
            .arg("/C")
            .raw_arg(format!("start \"Mahzen\" cmd /k \"{script}\""))
            .spawn()
            .map(|_| ())
            .map_err(|error| terminal_error("Command Prompt", &error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_pipe_is_the_only_socket() {
        let hosts: Vec<_> = socket_candidates(&Env::default())
            .into_iter()
            .map(|c| c.host)
            .collect();
        assert_eq!(hosts, [DOCKER_PIPE]);
    }

    #[test]
    fn docker_desktop_starts_from_program_files() {
        let env = Env {
            program_files: Some(PathBuf::from(r"D:\Apps")),
            ..Env::default()
        };
        let providers = providers(&env);
        assert!(providers[0].start.contains("Docker Desktop.exe"));
        assert!(providers[0].start.starts_with(r#"start "" "D:\Apps"#));
        assert_eq!(providers[1].stop, "rdctl shutdown");
    }

    #[test]
    fn exec_script_sets_host_and_runs_docker() {
        let args = vec![
            "docker".to_string(),
            "exec".into(),
            "-it".into(),
            "a b".into(),
            "sh".into(),
        ];
        let script = exec_script(&args, Some(DOCKER_PIPE), &Env::default());
        assert!(script.contains("set \"DOCKER_HOST=npipe:////./pipe/docker_engine\""));
        assert!(script.contains("docker exec -it \"a b\" sh\r\n"));
    }
}
