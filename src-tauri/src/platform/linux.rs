//! Linux: systemd Docker and Docker Desktop; gnome-terminal, konsole and kitty.
//! There is no window material on Linux; the panel is drawn opaque. Most desktops do
//! not report tray clicks, so the panel opens from the tray menu and the shortcut.

use std::path::PathBuf;

use tauri::tray::MouseButtonState;

use super::{Env, Probe, ProviderSpec, SocketCandidate, TerminalSpec};

pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Up;
pub const TRAY_CLICK_OPENS_PANEL: bool = false;

pub const DEFAULT_TERMINAL: &str = "gnome-terminal";
pub const TERMINALS: &[TerminalSpec] = &[
    TerminalSpec {
        id: "gnome-terminal",
        name: "GNOME Terminal",
    },
    TerminalSpec {
        id: "konsole",
        name: "Konsole",
    },
    TerminalSpec {
        id: "kitty",
        name: "kitty",
    },
];

pub fn socket_candidates(env: &Env) -> Vec<SocketCandidate> {
    let mut candidates = vec![SocketCandidate::unix(
        "System",
        &PathBuf::from("/var/run/docker.sock"),
    )];
    if let Some(runtime) = &env.runtime_dir {
        candidates.push(SocketCandidate::unix(
            "Rootless",
            &runtime.join("docker.sock"),
        ));
    }
    candidates.push(SocketCandidate::unix(
        "Docker Desktop",
        &env.home.join(".docker/desktop/docker.sock"),
    ));
    candidates
}

pub fn providers(env: &Env) -> Vec<ProviderSpec> {
    vec![
        ProviderSpec {
            id: "systemd",
            name: "Docker (systemd)",
            host: "unix:///var/run/docker.sock".into(),
            // pkexec asks for privileges with a graphical prompt.
            start: "pkexec systemctl start docker".into(),
            stop: "pkexec systemctl stop docker docker.socket".into(),
            probes: vec![Probe::Binary("dockerd")],
        },
        ProviderSpec {
            id: "docker-desktop",
            name: "Docker Desktop",
            host: format!(
                "unix://{}",
                env.home.join(".docker/desktop/docker.sock").display()
            ),
            start: "systemctl --user start docker-desktop".into(),
            stop: "systemctl --user stop docker-desktop".into(),
            probes: vec![Probe::Path(PathBuf::from("/opt/docker-desktop"))],
        },
    ]
}

pub fn extra_bin_dirs(_env: &Env) -> Vec<PathBuf> {
    [
        "/usr/local/sbin",
        "/usr/local/bin",
        "/usr/sbin",
        "/usr/bin",
        "/sbin",
        "/bin",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

pub fn binary_names(name: &str) -> Vec<String> {
    vec![name.to_string()]
}

pub fn shell_process(command: &str) -> tokio::process::Command {
    let mut process = tokio::process::Command::new("/bin/sh");
    process.arg("-c").arg(command);
    process
}

/// Program and arguments that make the chosen terminal run the script.
fn terminal_args(terminal: &str, script: &str) -> (&'static str, Vec<String>) {
    match terminal {
        "konsole" => ("konsole", vec!["-e".into(), script.into()]),
        "kitty" => ("kitty", vec![script.into()]),
        _ => ("gnome-terminal", vec!["--".into(), script.into()]),
    }
}

#[cfg(target_os = "linux")]
pub use glue::*;

#[cfg(target_os = "linux")]
mod glue {
    use std::process::Command;

    use tauri::{App, WebviewWindow};

    use super::super::{Env, terminal_error, unix_exec_script, write_temp_script};
    use super::terminal_args;

    pub fn configure_app(_app: &mut App) {}

    pub fn apply_panel_effect(_window: &WebviewWindow, _corner_radius: f64) -> bool {
        false
    }

    pub fn open_terminal(
        terminal: &str,
        args: &[String],
        docker_host: Option<&str>,
        env: &Env,
    ) -> Result<(), String> {
        let script = write_temp_script(&unix_exec_script(args, docker_host, env), "sh")?;
        let (program, args) = terminal_args(terminal, &script.to_string_lossy());
        Command::new(program)
            .args(args)
            .env("PATH", env.command_path())
            .spawn()
            .map(|_| ())
            .map_err(|error| terminal_error(program, &error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Paths are joined with the separator of the build machine: `\` on Windows.
    #[test]
    #[cfg_attr(target_os = "windows", ignore = "Unix paths")]
    fn system_socket_comes_first() {
        let env = Env {
            home: PathBuf::from("/home/ali"),
            runtime_dir: Some(PathBuf::from("/run/user/1000")),
            ..Env::default()
        };
        let hosts: Vec<_> = socket_candidates(&env)
            .into_iter()
            .map(|c| c.host)
            .collect();
        assert_eq!(
            hosts,
            [
                "unix:///var/run/docker.sock",
                "unix:///run/user/1000/docker.sock",
                "unix:///home/ali/.docker/desktop/docker.sock",
            ]
        );
    }

    #[test]
    fn systemd_commands_ask_for_privileges() {
        let providers = providers(&Env::default());
        assert!(providers[0].start.starts_with("pkexec "));
    }

    #[test]
    fn terminal_arguments() {
        assert_eq!(terminal_args("kitty", "/t/x.sh").1, ["/t/x.sh"]);
        assert_eq!(terminal_args("konsole", "/t/x.sh").1, ["-e", "/t/x.sh"]);
        assert_eq!(terminal_args("bilinmeyen", "/t/x.sh").0, "gnome-terminal");
    }
}
