//! macOS: Colima, OrbStack and Docker Desktop; Terminal.app, iTerm2, Ghostty and Warp.

use std::path::PathBuf;

use tauri::tray::MouseButtonState;

use super::{Env, Probe, ProviderSpec, SocketCandidate, TerminalSpec};

/// Menu bar items open as soon as the mouse button goes down, not on release.
pub const TRAY_TOGGLE_STATE: MouseButtonState = MouseButtonState::Down;
pub const TRAY_CLICK_OPENS_PANEL: bool = true;

pub const DEFAULT_TERMINAL: &str = "terminal";
pub const TERMINALS: &[TerminalSpec] = &[
    TerminalSpec {
        id: "terminal",
        name: "Terminal.app",
    },
    TerminalSpec {
        id: "iterm",
        name: "iTerm2",
    },
    TerminalSpec {
        id: "ghostty",
        name: "Ghostty",
    },
    TerminalSpec {
        id: "warp",
        name: "Warp",
    },
];

pub fn socket_candidates(env: &Env) -> Vec<SocketCandidate> {
    let home = &env.home;
    vec![
        SocketCandidate::unix("Colima", &home.join(".colima/default/docker.sock")),
        SocketCandidate::unix("OrbStack", &home.join(".orbstack/run/docker.sock")),
        SocketCandidate::unix("Docker Desktop", &home.join(".docker/run/docker.sock")),
        SocketCandidate::unix("System", &PathBuf::from("/var/run/docker.sock")),
    ]
}

pub fn providers(env: &Env) -> Vec<ProviderSpec> {
    let home = &env.home;
    let host = |path: &str| format!("unix://{}", home.join(path).display());
    vec![
        ProviderSpec {
            id: "colima",
            name: "Colima",
            host: host(".colima/default/docker.sock"),
            start: "colima start".into(),
            stop: "colima stop".into(),
            probes: vec![Probe::Binary("colima")],
        },
        ProviderSpec {
            id: "orbstack",
            name: "OrbStack",
            host: host(".orbstack/run/docker.sock"),
            start: "orbctl start".into(),
            stop: "orbctl stop".into(),
            probes: vec![
                Probe::Binary("orbctl"),
                Probe::Path(PathBuf::from("/Applications/OrbStack.app")),
            ],
        },
        ProviderSpec {
            id: "docker-desktop",
            name: "Docker Desktop",
            host: host(".docker/run/docker.sock"),
            start: "open -a Docker".into(),
            stop: r#"osascript -e 'quit app "Docker"'"#.into(),
            probes: vec![
                Probe::Path(PathBuf::from("/Applications/Docker.app")),
                Probe::Path(home.join("Applications/Docker.app")),
            ],
        },
    ]
}

/// Provider install locations missing from the `PATH` of an app launched from Finder.
pub fn extra_bin_dirs(env: &Env) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        env.home.join(".orbstack/bin"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ]
}

pub fn binary_names(name: &str) -> Vec<String> {
    vec![name.to_string()]
}

pub fn shell_process(command: &str) -> tokio::process::Command {
    let mut process = tokio::process::Command::new("/bin/sh");
    process.arg("-c").arg(command);
    process
}

/// Warp launch configuration that runs the script in a new window.
fn warp_launch_config(script: &str, home: &str) -> String {
    format!(
        "---\nname: Mahzen exec\nwindows:\n  - tabs:\n      - title: Mahzen\n        layout:\n          \
         cwd: {}\n          commands:\n            - exec: {}\n",
        yaml_string(home),
        yaml_string(script)
    )
}

/// Quotes a value as a YAML double-quoted string; a JSON string is one.
fn yaml_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

/// Escapes a value for use inside an AppleScript string literal.
fn applescript_string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(target_os = "macos")]
pub use glue::*;

#[cfg(target_os = "macos")]
mod glue {
    use std::process::Command;

    use tauri::{ActivationPolicy, App, WebviewWindow};
    use window_vibrancy::{NSVisualEffectMaterial, NSVisualEffectState, apply_vibrancy};

    use super::super::{Env, terminal_error, unix_exec_script, write_temp_script};
    use super::{applescript_string, warp_launch_config};

    /// Makes the app a menu bar app that stays out of the Dock and the app switcher.
    /// The bundled app gets the same from `LSUIElement` in `Info.plist`; this call also
    /// keeps the Dock clean when running unbundled with `cargo tauri dev`.
    pub fn configure_app(app: &mut App) {
        app.set_activation_policy(ActivationPolicy::Accessory);
    }

    /// Puts the system's blurred material (`NSVisualEffectView`) behind the panel.
    /// Returns `true` when applied; only then does the UI make its surfaces translucent.
    pub fn apply_panel_effect(window: &WebviewWindow, corner_radius: f64) -> bool {
        let applied = apply_vibrancy(
            window,
            NSVisualEffectMaterial::Popover,
            // Keep the material vivid even when the panel is not focused.
            Some(NSVisualEffectState::Active),
            Some(corner_radius),
        );
        if let Err(error) = &applied {
            eprintln!("Could not apply vibrancy, drawing the panel opaque: {error}");
        }
        applied.is_ok()
    }

    /// Runs `args` (`docker exec -it …`) in a new window of the chosen terminal app.
    pub fn open_terminal(
        terminal: &str,
        args: &[String],
        docker_host: Option<&str>,
        env: &Env,
    ) -> Result<(), String> {
        let script = write_temp_script(&unix_exec_script(args, docker_host, env), "command")?;
        let script = script.to_string_lossy().into_owned();
        let mut command = match terminal {
            "iterm" => {
                let mut command = Command::new("osascript");
                command.arg("-e").arg(format!(
                    "tell application \"iTerm\"\nactivate\ncreate window with default profile \
                     command {}\nend tell",
                    applescript_string(&script)
                ));
                command
            }
            "ghostty" => {
                let mut command = Command::new("open");
                command.args(["-na", "Ghostty", "--args", "-e", &script]);
                command
            }
            "warp" => {
                let dir = env.home.join(".warp/launch_configurations");
                std::fs::create_dir_all(&dir)
                    .map_err(|error| terminal_error("Warp", &error.to_string()))?;
                let config = warp_launch_config(&script, &env.home.to_string_lossy());
                std::fs::write(dir.join("mahzen-exec.yaml"), config)
                    .map_err(|error| terminal_error("Warp", &error.to_string()))?;
                let mut command = Command::new("open");
                command.arg("warp://launch/mahzen-exec.yaml");
                command
            }
            // Terminal.app runs a `.command` file in a new window.
            _ => {
                let mut command = Command::new("open");
                command.args(["-a", "Terminal", &script]);
                command
            }
        };
        let name = super::TERMINALS
            .iter()
            .find(|t| t.id == terminal)
            .map_or("Terminal", |t| t.name);
        let output = command
            .output()
            .map_err(|error| terminal_error(name, &error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(terminal_error(name, &reason))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Paths are joined with the separator of the build machine: `\` on Windows.
    #[test]
    #[cfg_attr(target_os = "windows", ignore = "Unix paths")]
    fn sockets_follow_the_documented_order() {
        let env = Env {
            home: PathBuf::from("/Users/ali"),
            ..Env::default()
        };
        let hosts: Vec<_> = socket_candidates(&env)
            .into_iter()
            .map(|c| c.host)
            .collect();
        assert_eq!(
            hosts,
            [
                "unix:///Users/ali/.colima/default/docker.sock",
                "unix:///Users/ali/.orbstack/run/docker.sock",
                "unix:///Users/ali/.docker/run/docker.sock",
                "unix:///var/run/docker.sock",
            ]
        );
    }

    #[test]
    fn providers_have_start_and_stop_commands() {
        let env = Env {
            home: PathBuf::from("/Users/ali"),
            ..Env::default()
        };
        let providers = providers(&env);
        let colima = &providers[0];
        assert_eq!(
            (colima.start.as_str(), colima.stop.as_str()),
            ("colima start", "colima stop")
        );
        let desktop = providers.iter().find(|p| p.id == "docker-desktop").unwrap();
        assert_eq!(desktop.start, "open -a Docker");
    }

    #[test]
    fn applescript_strings_are_escaped() {
        assert_eq!(
            applescript_string(r#"/tmp/a "b"\c"#),
            r#""/tmp/a \"b\"\\c""#
        );
    }

    #[test]
    fn warp_config_runs_the_script() {
        let config = warp_launch_config("/tmp/x.command", "/Users/ali");
        assert!(config.contains("- exec: \"/tmp/x.command\""));
        assert!(config.contains("cwd: \"/Users/ali\""));
    }

    #[test]
    fn warp_config_escapes_quotes_and_line_breaks() {
        let config = warp_launch_config("/tmp/x.command", "/Users/a\"b\nexec: evil");
        assert!(config.contains(r#"cwd: "/Users/a\"b\nexec: evil""#));
        // The line break stays inside the string: no extra key starts a line.
        assert!(
            !config
                .lines()
                .any(|line| line.trim_start().starts_with("exec:"))
        );
    }
}
