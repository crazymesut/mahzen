//! The expanded container row: inspect data and a CPU/memory stream that only runs
//! while the row is open.

use std::collections::HashMap;
use std::sync::Mutex;

use bollard::models::{ContainerInspectResponse, ContainerStatsResponse};
use bollard::query_parameters::StatsOptionsBuilder;
use futures_util::StreamExt;
use serde::Serialize;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

use crate::containers::{Live, Port};
use crate::engine::Engine;
use crate::error::{AppError, AppResult};

pub const STATS_EVENT: &str = "container:stats";

const CONFIG_FILES_LABEL: &str = "com.docker.compose.project.config_files";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub name: String,
    pub ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub id: String,
    pub name: String,
    pub image: String,
    pub running: bool,
    /// RFC 3339 start time while running.
    pub started_at: Option<String>,
    pub ports: Vec<Port>,
    pub networks: Vec<Network>,
    /// Compose file, home folder shortened.
    pub compose_file: Option<String>,
    /// URLs from Traefik router rules.
    pub domains: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    /// Percent of one CPU; can exceed 100 on multi-core use.
    pub cpu: f64,
    pub memory_used: u64,
    pub memory_limit: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsEvent<'a> {
    id: &'a str,
    #[serde(flatten)]
    stats: Stats,
}

/// Stats streams by container id.
#[derive(Default)]
pub struct StatsTasks(Mutex<HashMap<String, JoinHandle<()>>>);

/// Hosts in Traefik router rules, with `https` for routers that use TLS.
pub fn traefik_urls(labels: &HashMap<String, String>) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rules: Vec<_> = labels
        .iter()
        .filter_map(|(key, value)| {
            let router = key
                .strip_prefix("traefik.http.routers.")?
                .strip_suffix(".rule")?;
            Some((router, value))
        })
        .collect();
    rules.sort();
    for (router, rule) in rules {
        let tls_prefix = format!("traefik.http.routers.{router}.tls");
        let tls = labels
            .iter()
            .any(|(key, value)| key.starts_with(&tls_prefix) && value != "false");
        let scheme = if tls { "https" } else { "http" };
        for host in rule_hosts(rule) {
            let url = format!("{scheme}://{host}");
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
    }
    urls
}

/// Backtick-quoted values inside `Host(...)` matchers of a rule.
fn rule_hosts(rule: &str) -> Vec<String> {
    let mut hosts = Vec::new();
    let mut rest = rule;
    while let Some(start) = rest.find("Host(") {
        // `HostRegexp(` and `HostSNI(` do not match "Host(" so need no special case.
        let after = &rest[start + "Host(".len()..];
        let end = after.find(')').unwrap_or(after.len());
        let mut inside = &after[..end];
        while let Some(open) = inside.find('`') {
            let Some(close) = inside[open + 1..].find('`') else {
                break;
            };
            hosts.push(inside[open + 1..open + 1 + close].to_string());
            inside = &inside[open + close + 2..];
        }
        rest = &after[end..];
    }
    hosts
}

/// CPU use between two samples, the way `docker stats` computes it.
pub fn cpu_percent(stats: &ContainerStatsResponse) -> f64 {
    let usage = |s: &Option<bollard::models::ContainerCpuStats>| {
        let s = s.as_ref();
        (
            s.and_then(|s| s.cpu_usage.as_ref())
                .and_then(|u| u.total_usage)
                .unwrap_or(0),
            s.and_then(|s| s.system_cpu_usage).unwrap_or(0),
        )
    };
    let (cpu, system) = usage(&stats.cpu_stats);
    let (pre_cpu, pre_system) = usage(&stats.precpu_stats);
    // The first sample of a stream has no previous reading to compare with.
    if pre_system == 0 {
        return 0.0;
    }
    let cpu_delta = cpu.saturating_sub(pre_cpu) as f64;
    let system_delta = system.saturating_sub(pre_system) as f64;
    if cpu_delta <= 0.0 || system_delta <= 0.0 {
        return 0.0;
    }
    let cpus = stats
        .cpu_stats
        .as_ref()
        .and_then(|s| {
            s.online_cpus.or_else(|| {
                s.cpu_usage
                    .as_ref()
                    .and_then(|u| u.percpu_usage.as_ref())
                    .map(|p| p.len() as u32)
            })
        })
        .unwrap_or(1)
        .max(1);
    cpu_delta / system_delta * f64::from(cpus) * 100.0
}

/// Memory in use without the page cache, the way `docker stats` shows it.
pub fn memory(stats: &ContainerStatsResponse) -> (u64, u64) {
    let Some(memory) = stats.memory_stats.as_ref() else {
        return (0, 0);
    };
    let usage = memory.usage.unwrap_or(0);
    let cache = memory
        .stats
        .as_ref()
        .and_then(|s| {
            s.get("inactive_file")
                .or_else(|| s.get("total_inactive_file"))
                .or_else(|| s.get("cache"))
        })
        .copied()
        .unwrap_or(0);
    (usage.saturating_sub(cache), memory.limit.unwrap_or(0))
}

fn detail_from(inspect: ContainerInspectResponse, ports: Vec<Port>, app: &AppHandle) -> Detail {
    let config = inspect.config.unwrap_or_default();
    let labels = config.labels.unwrap_or_default();
    let state = inspect.state.unwrap_or_default();
    let running = state.running.unwrap_or(false);
    let mut networks: Vec<Network> = inspect
        .network_settings
        .and_then(|n| n.networks)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, endpoint)| Network {
            name,
            ip: endpoint.ip_address.filter(|ip| !ip.is_empty()),
        })
        .collect();
    networks.sort_by(|a, b| a.name.cmp(&b.name));
    let env = app.state::<Engine>().env().clone();
    let compose_file = labels
        .get(CONFIG_FILES_LABEL)
        .and_then(|files| files.split(',').next())
        .map(|file| env.display_path(file.trim()));
    Detail {
        id: inspect.id.unwrap_or_default(),
        name: inspect
            .name
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_string(),
        image: config.image.unwrap_or_default(),
        running,
        started_at: state.started_at.filter(|_| running),
        ports,
        networks,
        compose_file,
        domains: traefik_urls(&labels),
    }
}

#[tauri::command]
pub async fn container_detail(app: AppHandle, id: String) -> AppResult<Detail> {
    let docker = app.state::<Engine>().docker()?;
    let ports = app
        .state::<Live>()
        .list()
        .find(&id)
        .map(|c| c.ports.clone())
        .unwrap_or_default();
    let inspect = docker
        .inspect_container(&id, None)
        .await
        .map_err(|e| AppError::docker("error.container.inspect", e))?;
    Ok(detail_from(inspect, ports, &app))
}

#[tauri::command]
pub fn stats_watch(app: AppHandle, id: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let task_app = app.clone();
    let task_id = id.clone();
    let task = tauri::async_runtime::spawn(async move {
        let options = StatsOptionsBuilder::default().stream(true).build();
        let mut stream = docker.stats(&task_id, Some(options));
        while let Some(Ok(sample)) = stream.next().await {
            let (memory_used, memory_limit) = memory(&sample);
            let stats = Stats {
                cpu: cpu_percent(&sample),
                memory_used,
                memory_limit,
            };
            let _ = task_app.emit(
                STATS_EVENT,
                StatsEvent {
                    id: &task_id,
                    stats,
                },
            );
        }
    });
    if let Ok(mut tasks) = app.state::<StatsTasks>().0.lock()
        && let Some(old) = tasks.insert(id, task)
    {
        old.abort();
    }
    Ok(())
}

#[tauri::command]
pub fn stats_unwatch(app: AppHandle, id: String) {
    if let Ok(mut tasks) = app.state::<StatsTasks>().0.lock()
        && let Some(task) = tasks.remove(&id)
    {
        task.abort();
    }
}

pub fn stop_all_stats(app: &AppHandle) {
    if let Ok(mut tasks) = app.state::<StatsTasks>().0.lock() {
        for (_, task) in tasks.drain() {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use bollard::models::{ContainerCpuStats, ContainerCpuUsage, ContainerMemoryStats};

    use super::*;

    fn labels(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn traefik_hosts_become_urls() {
        let labels = labels(&[
            ("traefik.enable", "true"),
            ("traefik.http.routers.divan.rule", "Host(`divan.localhost`)"),
            (
                "traefik.http.routers.api.rule",
                "Host(`api.test`) || (Host(`a.test`, `b.test`) && PathPrefix(`/v1`))",
            ),
            ("traefik.http.routers.api.tls", "true"),
        ]);
        assert_eq!(
            traefik_urls(&labels),
            [
                "https://api.test",
                "https://a.test",
                "https://b.test",
                "http://divan.localhost"
            ]
        );
    }

    #[test]
    fn host_regexp_is_not_a_host() {
        assert!(rule_hosts("HostRegexp(`{sub:[a-z]+}.test`)").is_empty());
    }

    fn cpu(total: u64, system: u64) -> Option<ContainerCpuStats> {
        Some(ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(total),
                ..ContainerCpuUsage::default()
            }),
            system_cpu_usage: Some(system),
            online_cpus: Some(4),
            ..ContainerCpuStats::default()
        })
    }

    #[test]
    fn cpu_percent_matches_docker_stats() {
        let stats = ContainerStatsResponse {
            cpu_stats: cpu(1_200, 20_000),
            precpu_stats: cpu(1_000, 10_000),
            ..ContainerStatsResponse::default()
        };
        // 200 / 10000 of the machine × 4 CPUs = 8 %.
        assert!((cpu_percent(&stats) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn first_sample_has_no_cpu_use() {
        let stats = ContainerStatsResponse {
            cpu_stats: cpu(1_000, 10_000),
            ..ContainerStatsResponse::default()
        };
        assert_eq!(cpu_percent(&stats), 0.0);
    }

    #[test]
    fn memory_excludes_the_page_cache() {
        let stats = ContainerStatsResponse {
            memory_stats: Some(ContainerMemoryStats {
                usage: Some(500),
                limit: Some(2_000),
                stats: Some(HashMap::from([("inactive_file".to_string(), 100)])),
                ..ContainerMemoryStats::default()
            }),
            ..ContainerStatsResponse::default()
        };
        assert_eq!(memory(&stats), (400, 2_000));
    }
}
