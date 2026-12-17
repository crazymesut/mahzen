//! Engine providers: which ones are installed, the commands they use (with the
//! user's overrides) and running those commands.

use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;

use crate::i18n::t;
use crate::platform::{self, Env};
use crate::settings::Settings;

/// Upper bound for a start/stop command; `colima start` can take minutes.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    /// Address the provider's engine listens on.
    pub host: String,
    /// The same address for display, with the home folder shortened.
    pub socket: String,
    pub installed: bool,
    pub default_start: String,
    pub default_stop: String,
    /// Commands in effect: the user's override, or the default.
    pub start: String,
    pub stop: String,
}

pub fn list(env: &Env, settings: &Settings) -> Vec<ProviderInfo> {
    platform::providers(env)
        .into_iter()
        .map(|spec| {
            let installed = platform::is_installed(&spec, env);
            let custom = settings.command_override(spec.id);
            ProviderInfo {
                id: spec.id.into(),
                name: spec.name.into(),
                socket: display_host(&spec.host, env),
                host: spec.host,
                installed,
                start: custom.start.unwrap_or_else(|| spec.start.clone()),
                stop: custom.stop.unwrap_or_else(|| spec.stop.clone()),
                default_start: spec.start,
                default_stop: spec.stop,
            }
        })
        .collect()
}

/// Shows a Docker address the way users know it: a socket path or a pipe name.
pub fn display_host(host: &str, env: &Env) -> String {
    if let Some(path) = host.strip_prefix("unix://") {
        env.display_path(path)
    } else if let Some(pipe) = host.strip_prefix("npipe://") {
        pipe.replace('/', "\\")
    } else {
        host.to_string()
    }
}

/// Picks the provider the engine switch controls:
/// 1. the one chosen in the settings,
/// 2. the one whose socket the engine is answering on,
/// 3. the first installed one.
pub fn choose<'a>(
    providers: &'a [ProviderInfo],
    preferred: Option<&str>,
    connected_host: Option<&str>,
) -> Option<&'a ProviderInfo> {
    if let Some(chosen) = preferred.and_then(|id| providers.iter().find(|p| p.id == id)) {
        return Some(chosen);
    }
    if let Some(host) = connected_host {
        let serving: Vec<&ProviderInfo> = providers
            .iter()
            .filter(|p| same_host(&p.host, host))
            .collect();
        if let Some(provider) = serving
            .iter()
            .find(|p| p.installed)
            .or_else(|| serving.first())
        {
            return Some(*provider);
        }
    }
    providers.iter().find(|p| p.installed)
}

/// Whether two Docker addresses reach the same engine. Unix sockets are compared by
/// their resolved path, so `/var/run/docker.sock` linked to OrbStack's socket counts as
/// OrbStack's.
pub fn same_host(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.strip_prefix("unix://"), b.strip_prefix("unix://")) {
        (Some(a), Some(b)) => match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        },
        _ => false,
    }
}

/// The provider whose socket this address is, if it is one of theirs.
pub fn owner<'a>(providers: &'a [ProviderInfo], host: &str) -> Option<&'a ProviderInfo> {
    providers.iter().find(|p| same_host(&p.host, host))
}

/// Whether an engine reached on `host` can be the given provider's: its own socket, or
/// an address no other provider owns (`DOCKER_HOST`, the system socket).
pub fn may_serve(provider: &ProviderInfo, providers: &[ProviderInfo], host: &str) -> bool {
    owner(providers, host).is_none_or(|owner| owner.id == provider.id)
}

/// Runs a start/stop command and turns a failure into a message that names the
/// command and the reason.
pub async fn run(command: &str, env: &Env) -> Result<(), String> {
    let mut process = platform::shell_command(command, env);
    process
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = match tokio::time::timeout(COMMAND_TIMEOUT, process.output()).await {
        Err(_) => return Err(t("error.provider.timeout", &[("command", command)])),
        Ok(Err(error)) => {
            return Err(t(
                "error.provider.failed",
                &[("command", command), ("reason", &error.to_string())],
            ));
        }
        Ok(Ok(output)) => output,
    };
    if output.status.success() {
        return Ok(());
    }
    let reason = last_line(&output.stderr)
        .or_else(|| last_line(&output.stdout))
        .unwrap_or_else(|| {
            t(
                "error.provider.exitCode",
                &[("code", &output.status.code().unwrap_or(-1).to_string())],
            )
        });
    Err(t(
        "error.provider.failed",
        &[("command", command), ("reason", &reason)],
    ))
}

fn last_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(id: &str, host: &str, installed: bool) -> ProviderInfo {
        ProviderInfo {
            id: id.into(),
            name: id.into(),
            host: host.into(),
            socket: host.into(),
            installed,
            default_start: format!("{id} start"),
            default_stop: format!("{id} stop"),
            start: format!("{id} start"),
            stop: format!("{id} stop"),
        }
    }

    fn sample() -> Vec<ProviderInfo> {
        vec![
            provider("colima", "unix:///c.sock", true),
            provider("orbstack", "unix:///o.sock", true),
            provider("docker-desktop", "unix:///d.sock", false),
        ]
    }

    #[test]
    fn the_chosen_provider_wins() {
        let providers = sample();
        let chosen = choose(&providers, Some("orbstack"), Some("unix:///c.sock"));
        assert_eq!(chosen.unwrap().id, "orbstack");
    }

    #[test]
    fn the_serving_provider_comes_next() {
        let providers = sample();
        let chosen = choose(&providers, None, Some("unix:///d.sock"));
        assert_eq!(chosen.unwrap().id, "docker-desktop");
    }

    #[test]
    fn otherwise_the_first_installed_one() {
        let providers = sample();
        assert_eq!(choose(&providers, None, None).unwrap().id, "colima");
        assert_eq!(
            choose(&providers, Some("missing"), Some("unix:///x.sock"))
                .unwrap()
                .id,
            "colima"
        );
    }

    #[test]
    fn a_socket_belongs_to_its_provider_only() {
        let providers = sample();
        let colima = &providers[0];
        assert!(may_serve(colima, &providers, "unix:///c.sock"));
        assert!(!may_serve(colima, &providers, "unix:///o.sock"));
        // Addresses no provider owns may be any provider's engine.
        assert!(may_serve(colima, &providers, "tcp://10.0.0.1:2375"));
        assert_eq!(owner(&providers, "unix:///o.sock").unwrap().id, "orbstack");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_socket_is_its_targets() {
        let dir = std::env::temp_dir().join(format!("mahzen-sock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("orb.sock");
        let link = dir.join("docker.sock");
        std::fs::write(&target, b"").unwrap();
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let target = format!("unix://{}", target.display());
        let link = format!("unix://{}", link.display());
        assert!(same_host(&link, &target));
        let providers = vec![provider("orbstack", &target, true)];
        assert_eq!(
            choose(&providers, None, Some(&link)).unwrap().id,
            "orbstack"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nothing_installed_means_no_provider() {
        let providers = vec![provider("colima", "unix:///c.sock", false)];
        assert!(choose(&providers, None, None).is_none());
    }

    #[test]
    fn overrides_replace_default_commands() {
        let env = Env {
            home: "/Users/ali".into(),
            ..Env::default()
        };
        let mut settings = Settings::default();
        let first = platform::providers(&env)[0].id;
        settings.commands.insert(
            first.into(),
            crate::settings::CommandOverride {
                start: Some("my start".into()),
                stop: None,
            },
        );
        let listed = list(&env, &settings);
        assert_eq!(listed[0].start, "my start");
        assert_eq!(listed[0].stop, listed[0].default_stop);
    }

    #[test]
    fn hosts_are_shown_as_paths() {
        let env = Env {
            home: "/Users/ali".into(),
            ..Env::default()
        };
        assert_eq!(
            display_host("unix:///Users/ali/.colima/default/docker.sock", &env),
            "~/.colima/default/docker.sock"
        );
        assert_eq!(
            display_host("npipe:////./pipe/docker_engine", &env),
            r"\\.\pipe\docker_engine"
        );
    }

    #[test]
    fn last_non_empty_line_is_the_reason() {
        assert_eq!(
            last_line(b"starting\nFATA[0001] vm failed\n\n").as_deref(),
            Some("FATA[0001] vm failed")
        );
        assert_eq!(last_line(b"  \n"), None);
    }
}
