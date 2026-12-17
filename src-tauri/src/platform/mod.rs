//! Everything platform specific lives in this layer: socket locations, engine
//! providers and their commands, opening a terminal, the window material. The core
//! only uses the shared types here and the names the current OS module exports.
//!
//! All three OS modules compile on every build (system calls sit behind their own
//! `cfg` gates), so `cargo clippy` and the tests on macOS also check the pure logic
//! of Windows and Linux.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod linux;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub mod macos;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub mod windows;

#[cfg(target_os = "linux")]
pub use linux as current;
#[cfg(target_os = "macos")]
pub use macos as current;
#[cfg(target_os = "windows")]
pub use windows as current;

pub use current::{
    DEFAULT_TERMINAL, TRAY_CLICK_OPENS_PANEL, TRAY_TOGGLE_STATE, apply_panel_effect, configure_app,
    open_terminal,
};

/// Environment the platform code reads. Tests build it by hand.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub home: PathBuf,
    pub docker_host: Option<String>,
    /// Linux: `$XDG_RUNTIME_DIR` (where rootless Docker puts its socket).
    pub runtime_dir: Option<PathBuf>,
    /// Windows: `%LOCALAPPDATA%`.
    pub local_app_data: Option<PathBuf>,
    /// Windows: `%ProgramFiles%`.
    pub program_files: Option<PathBuf>,
    /// `PATH` of the process environment.
    pub path: Option<OsString>,
}

impl Env {
    pub fn current() -> Self {
        let var_path = |name: &str| std::env::var_os(name).map(PathBuf::from);
        Self {
            home: std::env::home_dir().unwrap_or_default(),
            docker_host: std::env::var("DOCKER_HOST")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            runtime_dir: var_path("XDG_RUNTIME_DIR"),
            local_app_data: var_path("LOCALAPPDATA"),
            program_files: var_path("ProgramFiles"),
            path: std::env::var_os("PATH"),
        }
    }

    /// Folders to look for commands in: the process `PATH` plus the known install
    /// locations of providers. Apps launched from Finder do not see the `PATH` of the
    /// shell profile, so places like Homebrew are added explicitly.
    pub fn search_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self
            .path
            .as_ref()
            .map(|path| std::env::split_paths(path).collect())
            .unwrap_or_default();
        for extra in current::extra_bin_dirs(self) {
            if !dirs.contains(&extra) {
                dirs.push(extra);
            }
        }
        dirs
    }

    /// `PATH` handed to child processes: [`Env::search_dirs`].
    pub fn command_path(&self) -> OsString {
        std::env::join_paths(self.search_dirs()).unwrap_or_default()
    }

    /// Shortens the home folder to `~` for display.
    pub fn display_path(&self, path: &str) -> String {
        let home = self.home.to_string_lossy();
        match path.strip_prefix(home.as_ref()) {
            Some(rest) if !home.is_empty() && rest.starts_with(['/', '\\']) => format!("~{rest}"),
            _ => path.to_string(),
        }
    }
}

/// An address to try when connecting to Docker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketCandidate {
    /// Where it comes from: "DOCKER_HOST", "Colima" ...
    pub label: String,
    /// Address as bollard understands it: `unix:///…`, `npipe:////./pipe/…` or `tcp://…`.
    pub host: String,
}

impl SocketCandidate {
    pub fn new(label: &str, host: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            host: host.into(),
        }
    }

    pub fn unix(label: &str, path: &Path) -> Self {
        Self::new(label, format!("unix://{}", path.display()))
    }

    /// File system path of the address (unix sockets only).
    pub fn unix_path(&self) -> Option<&str> {
        self.host.strip_prefix("unix://")
    }
}

/// How to tell whether a provider is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// An executable with this name exists in one of the search folders.
    Binary(&'static str),
    /// This path exists (e.g. `/Applications/Docker.app`).
    Path(PathBuf),
}

/// An app that runs the Docker engine (Colima, OrbStack, Docker Desktop ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// The socket the provider opens.
    pub host: String,
    pub start: String,
    pub stop: String,
    pub probes: Vec<Probe>,
}

/// A terminal app exec can open in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct TerminalSpec {
    pub id: &'static str,
    pub name: &'static str,
}

pub fn socket_candidates(env: &Env) -> Vec<SocketCandidate> {
    let mut candidates = Vec::new();
    if let Some(host) = &env.docker_host {
        candidates.push(SocketCandidate::new("DOCKER_HOST", host.clone()));
    }
    for candidate in current::socket_candidates(env) {
        if !candidates.iter().any(|known| known.host == candidate.host) {
            candidates.push(candidate);
        }
    }
    candidates
}

pub fn providers(env: &Env) -> Vec<ProviderSpec> {
    current::providers(env)
}

pub fn terminals() -> &'static [TerminalSpec] {
    current::TERMINALS
}

/// Builds the process that runs a user command (e.g. `colima start`) in the platform shell.
pub fn shell_command(command: &str, env: &Env) -> tokio::process::Command {
    let mut process = current::shell_process(command);
    process.env("PATH", env.command_path());
    process.stdin(std::process::Stdio::null());
    process
}

pub fn find_binary(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names = current::binary_names(name);
    dirs.iter()
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

pub fn is_installed(spec: &ProviderSpec, env: &Env) -> bool {
    let dirs = env.search_dirs();
    spec.probes.iter().any(|probe| match probe {
        Probe::Binary(name) => find_binary(name, &dirs).is_some(),
        Probe::Path(path) => path.exists(),
    })
}

/// Quotes a value safely for a POSIX shell using single quotes.
// Windows uses its own `.cmd` script instead.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn sh_quote(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c))
    {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', r#"'\''"#))
}

/// Script the terminal runs on macOS and Linux: completes `PATH`, pins the engine
/// socket with `DOCKER_HOST` and hands over to `docker exec`.
// Windows uses its own `.cmd` script instead.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn unix_exec_script(args: &[String], docker_host: Option<&str>, env: &Env) -> String {
    let mut script = String::from("#!/bin/sh\n# Created by Mahzen.\n");
    let path = env
        .search_dirs()
        .iter()
        .map(|dir| dir.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(":");
    script.push_str(&format!("export PATH={}\n", sh_quote(&path)));
    if let Some(host) = docker_host {
        script.push_str(&format!("export DOCKER_HOST={}\n", sh_quote(host)));
    }
    // The script deletes itself once it runs; the terminal window stays open.
    script.push_str("rm -f \"$0\"\n");
    let command = args
        .iter()
        .map(|arg| sh_quote(arg))
        .collect::<Vec<_>>()
        .join(" ");
    script.push_str(&format!("exec {command}\n"));
    script
}

/// Writes the exec script to the temp folder and returns its path.
///
/// The temp folder can be shared with other users (`/tmp` on Linux), so the file is
/// always created new: a file or link someone placed at the same name beforehand is
/// never opened, and nobody else can read or change the script before it runs.
pub fn write_temp_script(content: &str, extension: &str) -> Result<PathBuf, String> {
    write_new_script(&std::env::temp_dir(), content, extension)
}

fn write_new_script(dir: &Path, content: &str, extension: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    // Picked once per run, so other users cannot guess the names ahead of time.
    static SALT: OnceLock<u32> = OnceLock::new();
    const ATTEMPTS: u32 = 32;

    let salt = *SALT.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos())
    });
    let mut last_error = None;
    for _ in 0..ATTEMPTS {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            "mahzen-exec-{}-{salt:x}-{n}.{extension}",
            std::process::id()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o700);
        }
        match options.open(&path) {
            Ok(mut file) => {
                file.write_all(content.as_bytes())
                    .map_err(|error| script_error(&path, &error))?;
                return Ok(path);
            }
            // Taken, by an earlier script or by someone else: try the next name.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                last_error = Some((path, error));
            }
            Err(error) => return Err(script_error(&path, &error)),
        }
    }
    let (path, error) = last_error.expect("at least one attempt was made");
    Err(script_error(&path, &error))
}

/// Message for a terminal app that could not be opened.
pub fn terminal_error(name: &str, reason: &str) -> String {
    crate::i18n::t("error.exec.terminal", &[("name", name), ("reason", reason)])
}

fn script_error(path: &Path, error: &std::io::Error) -> String {
    crate::i18n::t(
        "error.exec.script",
        &[
            ("path", &path.display().to_string()),
            ("reason", &error.to_string()),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            home: PathBuf::from("/Users/ali"),
            ..Env::default()
        }
    }

    #[test]
    fn docker_host_is_tried_first() {
        let env = Env {
            docker_host: Some("unix:///tmp/custom.sock".into()),
            ..env()
        };
        let candidates = socket_candidates(&env);
        assert_eq!(
            candidates[0],
            SocketCandidate::new("DOCKER_HOST", "unix:///tmp/custom.sock")
        );
    }

    #[test]
    fn docker_host_is_not_listed_twice() {
        let first = socket_candidates(&env())[0].clone();
        let env = Env {
            docker_host: Some(first.host.clone()),
            ..env()
        };
        let candidates = socket_candidates(&env);
        let same = candidates.iter().filter(|c| c.host == first.host).count();
        assert_eq!(same, 1);
    }

    #[test]
    fn home_is_shortened_for_display() {
        let env = env();
        assert_eq!(
            env.display_path("/Users/ali/.colima/default/docker.sock"),
            "~/.colima/default/docker.sock"
        );
        assert_eq!(
            env.display_path("/var/run/docker.sock"),
            "/var/run/docker.sock"
        );
        // A different folder that merely starts with the same letters is not shortened.
        assert_eq!(env.display_path("/Users/alim/x"), "/Users/alim/x");
    }

    #[test]
    fn shell_quoting_is_safe() {
        assert_eq!(sh_quote("divan-app-1"), "divan-app-1");
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), r#"'it'\''s'"#);
        assert_eq!(sh_quote(""), "''");
        assert_eq!(sh_quote("$(rm -rf /)"), "'$(rm -rf /)'");
    }

    #[test]
    fn exec_script_pins_the_engine_and_execs_docker() {
        let args = vec![
            "docker".to_string(),
            "exec".into(),
            "-it".into(),
            "divan-app-1".into(),
            "sh".into(),
        ];
        let script = unix_exec_script(
            &args,
            Some("unix:///Users/ali/.colima/default/docker.sock"),
            &env(),
        );
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(
            script.contains("export DOCKER_HOST=unix:///Users/ali/.colima/default/docker.sock\n")
        );
        assert!(script.ends_with("exec docker exec -it divan-app-1 sh\n"));
    }

    #[test]
    fn temp_script_is_private_and_never_reuses_a_name() {
        let dir = std::env::temp_dir().join(format!("mahzen-script-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = write_new_script(&dir, "echo one", "sh").unwrap();
        let second = write_new_script(&dir, "echo two", "sh").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "echo one");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&first).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn temp_script_does_not_follow_a_planted_link() {
        let dir = std::env::temp_dir().join(format!("mahzen-link-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("victim.txt");
        std::fs::write(&target, "keep").unwrap();
        // Whatever name comes next is taken by a link to someone else's file.
        let probe = write_new_script(&dir, "", "sh").unwrap();
        let name = probe.file_name().unwrap().to_string_lossy().into_owned();
        let (prefix, rest) = name.rsplit_once('-').unwrap();
        let n: u32 = rest.trim_end_matches(".sh").parse().unwrap();
        for next in n + 1..n + 8 {
            let _ = std::os::unix::fs::symlink(&target, dir.join(format!("{prefix}-{next}.sh")));
        }
        let script = write_new_script(&dir, "echo hi", "sh").unwrap();
        assert!(
            !std::fs::symlink_metadata(&script)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
