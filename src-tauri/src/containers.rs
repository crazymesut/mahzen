//! Containers: the grouped list, start/stop/restart actions, and the `/events`
//! stream that keeps the list live and spots crashes.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::models::{ContainerSummary, EventMessage, EventMessageTypeEnum};
use bollard::query_parameters::{
    EventsOptionsBuilder, ListContainersOptionsBuilder, RemoveContainerOptionsBuilder,
};
use futures_util::StreamExt;
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::engine::Engine;
use crate::error::{AppError, AppResult};
use crate::i18n::t;
use crate::images::PruneSummary;
use crate::settings::SettingsStore;

pub const LIST_EVENT: &str = "containers:list";

pub const PROJECT_LABEL: &str = "com.docker.compose.project";
pub const SERVICE_LABEL: &str = "com.docker.compose.service";
/// Version of the compose that made the container: 1.x is the old `docker-compose`.
const COMPOSE_VERSION_LABEL: &str = "com.docker.compose.version";

/// Events arriving within this window cause a single refresh.
const DEBOUNCE: Duration = Duration::from_millis(250);
/// A container that dies this long after a stop/kill request was stopped on purpose.
const STOP_GRACE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub private: u16,
    pub public: Option<u16>,
    pub ip: Option<String>,
    pub protocol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    pub image_id: String,
    /// Docker's state word: running, exited, created, paused ...
    pub state: String,
    /// Docker's human status, e.g. "Up 3 hours".
    pub status: String,
    pub running: bool,
    pub ports: Vec<Port>,
    pub project: Option<String>,
    pub service: Option<String>,
    /// Made by the old `docker-compose` (v1) rather than `docker compose`.
    pub legacy_compose: bool,
    /// Outside any compose project and not in use; the cleanup removes these.
    pub unused: bool,
    pub created: i64,
    /// Names of the volumes it mounts.
    #[serde(skip)]
    pub volumes: Vec<String>,
    /// Names of the networks it is on, also while it is stopped.
    #[serde(skip)]
    pub networks: Vec<String>,
}

/// Who uses an image, a volume or a network.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Users {
    /// Names of the containers (running or not), sorted.
    pub used_by: Vec<String>,
    /// Compose projects of those containers, sorted.
    pub projects: Vec<String>,
    /// A container outside any compose project is among them.
    pub standalone: bool,
}

impl Users {
    pub fn of<'a>(containers: impl Iterator<Item = &'a Container>) -> Self {
        let mut users = Self::default();
        for container in containers {
            users.used_by.push(container.name.clone());
            match &container.project {
                Some(project) => users.projects.push(project.clone()),
                None => users.standalone = true,
            }
        }
        users.used_by.sort();
        users.projects.sort();
        users.projects.dedup();
        users
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// Compose project; `None` for containers outside any project.
    pub project: Option<String>,
    /// The project was made by the old `docker-compose` (v1).
    pub legacy_compose: bool,
    pub containers: Vec<Container>,
    pub running: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerList {
    pub groups: Vec<Group>,
    pub running: usize,
    pub total: usize,
}

impl ContainerList {
    pub fn containers(&self) -> impl Iterator<Item = &Container> {
        self.groups.iter().flat_map(|g| g.containers.iter())
    }

    pub fn find(&self, id: &str) -> Option<&Container> {
        self.containers().find(|c| c.id == id || c.name == id)
    }
}

impl From<ContainerSummary> for Container {
    fn from(summary: ContainerSummary) -> Self {
        let labels = summary.labels.unwrap_or_default();
        let name = summary
            .names
            .unwrap_or_default()
            .first()
            .map(|n| n.trim_start_matches('/').to_string())
            .unwrap_or_default();
        let state = summary.state.map(|s| s.to_string()).unwrap_or_default();
        let mut ports: Vec<Port> = summary
            .ports
            .unwrap_or_default()
            .into_iter()
            .map(|p| Port {
                private: p.private_port,
                public: p.public_port,
                ip: p.ip,
                protocol: p.typ.map(|t| t.to_string()).unwrap_or_else(|| "tcp".into()),
            })
            .collect();
        // Docker lists IPv4 and IPv6 bindings separately; show each mapping once.
        ports.sort_by(|a, b| {
            (a.public.is_none(), a.public, a.private, &a.protocol).cmp(&(
                b.public.is_none(),
                b.public,
                b.private,
                &b.protocol,
            ))
        });
        ports.dedup_by(|a, b| {
            a.public == b.public && a.private == b.private && a.protocol == b.protocol
        });
        let project = labels.get(PROJECT_LABEL).cloned();
        let volumes = summary
            .mounts
            .unwrap_or_default()
            .into_iter()
            .filter(|m| m.typ.as_deref() == Some("volume"))
            .filter_map(|m| m.name)
            .collect();
        let networks = summary
            .network_settings
            .and_then(|n| n.networks)
            .unwrap_or_default()
            .into_keys()
            .collect();
        Self {
            id: summary.id.unwrap_or_default(),
            name,
            image: summary.image.unwrap_or_default(),
            image_id: summary.image_id.unwrap_or_default(),
            running: state == "running",
            // Paused and restarting containers are still in use.
            unused: project.is_none() && matches!(state.as_str(), "exited" | "created" | "dead"),
            state,
            status: summary.status.unwrap_or_default(),
            ports,
            project,
            service: labels.get(SERVICE_LABEL).cloned(),
            legacy_compose: labels
                .get(COMPOSE_VERSION_LABEL)
                .is_some_and(|v| v.trim_start_matches('v').starts_with("1.")),
            created: summary.created.unwrap_or_default(),
            volumes,
            networks,
        }
    }
}

/// Groups containers by compose project: projects by name, then the standalone ones.
pub fn build_list(containers: Vec<Container>) -> ContainerList {
    let total = containers.len();
    let running = containers.iter().filter(|c| c.running).count();
    let mut by_project: BTreeMap<(bool, String), Vec<Container>> = BTreeMap::new();
    for container in containers {
        let key = match &container.project {
            Some(project) => (false, project.to_lowercase()),
            None => (true, String::new()),
        };
        by_project.entry(key).or_default().push(container);
    }
    let groups = by_project
        .into_values()
        .map(|mut containers| {
            containers.sort_by_key(|c| c.name.to_lowercase());
            Group {
                project: containers[0].project.clone(),
                legacy_compose: containers.iter().any(|c| c.legacy_compose),
                running: containers.iter().filter(|c| c.running).count(),
                containers,
            }
        })
        .collect();
    ContainerList {
        groups,
        running,
        total,
    }
}

/// Live container state kept between refreshes.
#[derive(Default)]
pub struct Live {
    list: Mutex<ContainerList>,
    listener: Mutex<Option<JoinHandle<()>>>,
    crashes: Mutex<CrashWatch>,
}

impl Live {
    pub fn list(&self) -> ContainerList {
        self.list.lock().map(|l| l.clone()).unwrap_or_default()
    }

    fn set_list(&self, list: ContainerList) {
        if let Ok(mut current) = self.list.lock() {
            *current = list;
        }
    }
}

pub async fn fetch(docker: &Docker) -> AppResult<ContainerList> {
    let options = ListContainersOptionsBuilder::default().all(true).build();
    let summaries = docker
        .list_containers(Some(options))
        .await
        .map_err(|e| AppError::docker("error.containers.list", e))?;
    Ok(build_list(
        summaries.into_iter().map(Container::from).collect(),
    ))
}

/// Lists containers again and tells every window.
pub async fn refresh(app: &AppHandle) -> AppResult<ContainerList> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    publish(app, list.clone());
    Ok(list)
}

fn publish(app: &AppHandle, list: ContainerList) {
    crate::tray::show_running(app, list.running);
    let _ = app.emit(LIST_EVENT, &list);
    app.state::<Live>().set_list(list);
}

/// Called when the engine appears, disappears or moves to another socket.
pub async fn on_connection_changed(app: &AppHandle, docker: Option<Docker>) {
    let live = app.state::<Live>();
    if let Ok(mut listener) = live.listener.lock()
        && let Some(task) = listener.take()
    {
        task.abort();
    }
    crate::details::stop_all_stats(app);
    match docker {
        Some(docker) => {
            let task = tauri::async_runtime::spawn(listen(app.clone(), docker));
            if let Ok(mut listener) = live.listener.lock() {
                *listener = Some(task);
            }
            if let Err(error) = refresh(app).await {
                eprintln!("Container refresh failed: {error}");
            }
            let _ = crate::images::refresh(app).await;
            let _ = crate::volumes::refresh(app).await;
            let _ = crate::networks::refresh(app).await;
        }
        None => {
            publish(app, ContainerList::default());
            crate::images::clear(app);
            crate::volumes::clear(app);
            crate::networks::clear(app);
        }
    }
}

/// What an event means for the lists.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    pub containers: bool,
    pub images: bool,
    pub volumes: bool,
    pub networks: bool,
}

impl Effect {
    const ALL: Self = Self {
        containers: true,
        images: true,
        volumes: true,
        networks: true,
    };

    fn merge(&mut self, other: Self) {
        self.containers |= other.containers;
        self.images |= other.images;
        self.volumes |= other.volumes;
        self.networks |= other.networks;
    }
}

pub fn effect_of(kind: Option<EventMessageTypeEnum>, action: &str) -> Effect {
    match kind {
        Some(EventMessageTypeEnum::CONTAINER) => {
            // Exec, attach, top, copy and similar actions do not change the list.
            let relevant = matches!(
                action,
                "create"
                    | "start"
                    | "restart"
                    | "stop"
                    | "die"
                    | "kill"
                    | "destroy"
                    | "rename"
                    | "pause"
                    | "unpause"
                    | "update"
                    | "oom"
            ) || action.starts_with("health_status");
            // What containers use changes when they come and go.
            let usage = matches!(action, "create" | "destroy");
            Effect {
                containers: relevant,
                images: usage,
                volumes: usage,
                networks: usage,
            }
        }
        Some(EventMessageTypeEnum::IMAGE) => Effect {
            images: matches!(
                action,
                "pull" | "tag" | "untag" | "delete" | "import" | "load" | "prune"
            ),
            ..Effect::default()
        },
        Some(EventMessageTypeEnum::VOLUME) => Effect {
            // Mounts come with every container start and change nothing here.
            volumes: matches!(action, "create" | "destroy" | "prune"),
            ..Effect::default()
        },
        Some(EventMessageTypeEnum::NETWORK) => Effect {
            networks: matches!(
                action,
                "create" | "destroy" | "remove" | "prune" | "connect" | "disconnect"
            ),
            ..Effect::default()
        },
        _ => Effect::default(),
    }
}

/// Tells crashes apart from containers that were stopped on purpose.
#[derive(Debug, Default)]
pub struct CrashWatch {
    stop_requested: HashMap<String, Instant>,
}

impl CrashWatch {
    /// Feeds one container event; returns `true` when it is a crash: the container
    /// died with a non-zero exit code without anyone asking it to stop.
    pub fn observe(
        &mut self,
        id: &str,
        action: &str,
        exit_code: Option<&str>,
        now: Instant,
    ) -> bool {
        self.stop_requested
            .retain(|_, at| now.saturating_duration_since(*at) < STOP_GRACE);
        match action {
            "kill" | "stop" | "destroy" => {
                self.stop_requested.insert(id.to_string(), now);
                false
            }
            "die" => {
                let requested = self.stop_requested.remove(id).is_some();
                let failed = exit_code.is_some_and(|code| code.trim() != "0");
                failed && !requested
            }
            _ => false,
        }
    }
}

/// Delays between attempts to reopen a broken event stream.
#[derive(Debug)]
struct Backoff {
    next: Duration,
}

impl Backoff {
    const FIRST: Duration = Duration::from_secs(1);
    const MAX: Duration = Duration::from_secs(30);

    fn new() -> Self {
        Self { next: Self::FIRST }
    }

    /// The delay before the next attempt; each call doubles the following one.
    fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = (self.next * 2).min(Self::MAX);
        delay
    }

    fn reset(&mut self) {
        self.next = Self::FIRST;
    }
}

/// Keeps the `/events` stream open for as long as this connection is current.
/// `on_connection_changed` aborts the task when the engine goes away or moves, so a
/// stream that breaks while the engine still answers is reopened here, with backoff.
async fn listen(app: AppHandle, docker: Docker) {
    let mut backoff = Backoff::new();
    let mut reopened = false;
    loop {
        let opened = Instant::now();
        follow_events(&app, &docker, reopened).await;
        // If the engine itself went away, the monitor notices and stops this task.
        app.state::<Engine>().wake();
        // A stream that stayed open a while was healthy; start the backoff over.
        if opened.elapsed() >= Backoff::MAX {
            backoff.reset();
        }
        tokio::time::sleep(backoff.next_delay()).await;
        reopened = true;
    }
}

/// Follows one `/events` stream until it ends or fails. After a reconnect, the lists
/// are reloaded once because events may have been missed while the stream was down.
async fn follow_events(app: &AppHandle, docker: &Docker, resync: bool) {
    let mut filters = HashMap::new();
    filters.insert("type", vec!["container", "image", "volume", "network"]);
    let options = EventsOptionsBuilder::default().filters(&filters).build();
    let mut stream = docker.events(Some(options));
    let mut pending = if resync {
        Effect::ALL
    } else {
        Effect::default()
    };
    let mut deadline = resync.then(|| tokio::time::Instant::now() + DEBOUNCE);

    loop {
        let flush_at = deadline;
        tokio::select! {
            event = stream.next() => match event {
                Some(Ok(event)) => {
                    let effect = handle_event(app, &event);
                    pending.merge(effect);
                    if effect != Effect::default() && deadline.is_none() {
                        deadline = Some(tokio::time::Instant::now() + DEBOUNCE);
                    }
                }
                Some(Err(error)) => {
                    eprintln!("Docker event stream failed: {error}");
                    return;
                }
                None => return,
            },
            () = async {
                match flush_at {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            } => {
                deadline = None;
                if pending.containers {
                    let _ = refresh(app).await;
                }
                if pending.images {
                    let _ = crate::images::refresh(app).await;
                }
                if pending.volumes {
                    let _ = crate::volumes::refresh(app).await;
                }
                if pending.networks {
                    let _ = crate::networks::refresh(app).await;
                }
                pending = Effect::default();
            }
        }
    }
}

fn handle_event(app: &AppHandle, event: &EventMessage) -> Effect {
    let action = event.action.as_deref().unwrap_or_default();
    let effect = effect_of(event.typ, action);
    if event.typ == Some(EventMessageTypeEnum::CONTAINER) {
        let actor = event.actor.as_ref();
        let id = actor.and_then(|a| a.id.as_deref()).unwrap_or_default();
        let attributes = actor.and_then(|a| a.attributes.as_ref());
        let exit_code = attributes
            .and_then(|a| a.get("exitCode"))
            .map(String::as_str);
        let crashed = app
            .state::<Live>()
            .crashes
            .lock()
            .map(|mut watch| watch.observe(id, action, exit_code, Instant::now()))
            .unwrap_or(false);
        if crashed {
            let name = attributes
                .and_then(|a| a.get("name"))
                .map(String::as_str)
                .unwrap_or(id);
            notify_crash(app, name, exit_code.unwrap_or("?"));
        }
    }
    effect
}

fn notify_crash(app: &AppHandle, name: &str, exit_code: &str) {
    if !app.state::<SettingsStore>().get().notify_on_crash {
        return;
    }
    let shown = app
        .notification()
        .builder()
        .title(t("notify.crash.title", &[("name", name)]))
        .body(t(
            "notify.crash.body",
            &[("name", name), ("code", exit_code)],
        ))
        .show();
    if let Err(error) = shown {
        eprintln!("Could not show the crash notification: {error}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Start,
    Stop,
    Restart,
}

impl Action {
    fn error_key(self) -> &'static str {
        match self {
            Action::Start => "error.container.start",
            Action::Stop => "error.container.stop",
            Action::Restart => "error.container.restart",
        }
    }
}

async fn apply(docker: &Docker, container: &Container, action: Action) -> AppResult<()> {
    let result = match action {
        Action::Start => docker
            .start_container(&container.id, None)
            .await
            .map(|_| ()),
        Action::Stop => docker.stop_container(&container.id, None).await.map(|_| ()),
        Action::Restart => docker.restart_container(&container.id, None).await,
    };
    match result {
        Ok(()) => Ok(()),
        // Starting a running or stopping a stopped container is not a failure.
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: 304, ..
        }) => Ok(()),
        Err(error) => Err(AppError::docker_on(
            action.error_key(),
            &container.name,
            error,
        )),
    }
}

/// Runs `action` on all `targets` at once and reports the first failure.
async fn apply_all(app: &AppHandle, targets: Vec<Container>, action: Action) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let results = join_all(targets.iter().map(|c| apply(&docker, c, action))).await;
    let _ = refresh(app).await;
    results
        .into_iter()
        .collect::<AppResult<Vec<()>>>()
        .map(|_| ())
}

#[tauri::command]
pub async fn containers_list(app: AppHandle) -> ContainerList {
    if app.state::<Engine>().connection().is_none() {
        return ContainerList::default();
    }
    let cached = app.state::<Live>().list();
    if cached.total > 0 {
        return cached;
    }
    refresh(&app).await.unwrap_or_default()
}

#[tauri::command]
pub async fn container_action(app: AppHandle, id: String, action: Action) -> AppResult<()> {
    let container = app
        .state::<Live>()
        .list()
        .find(&id)
        .cloned()
        .ok_or_else(|| AppError::t("error.container.missing", &[]))?;
    apply_all(&app, vec![container], action).await
}

/// Picks the containers of a group an action applies to.
pub fn group_targets(group: &Group, action: Action) -> Vec<Container> {
    let pick = |running: bool| -> Vec<Container> {
        group
            .containers
            .iter()
            .filter(|c| c.running == running)
            .cloned()
            .collect()
    };
    match action {
        Action::Start => pick(false),
        Action::Stop => pick(true),
        // Restart what runs; when nothing runs, bring the whole group up.
        Action::Restart if group.running > 0 => pick(true),
        Action::Restart => group.containers.clone(),
    }
}

#[tauri::command]
pub async fn group_action(
    app: AppHandle,
    project: Option<String>,
    action: Action,
) -> AppResult<()> {
    let list = app.state::<Live>().list();
    let group = list
        .groups
        .iter()
        .find(|g| g.project == project)
        .ok_or_else(|| AppError::t("error.container.missing", &[]))?;
    apply_all(&app, group_targets(group, action), action).await
}

#[tauri::command]
pub async fn containers_stop_all(app: AppHandle) -> AppResult<()> {
    let targets = app
        .state::<Live>()
        .list()
        .containers()
        .filter(|c| c.running)
        .cloned()
        .collect();
    apply_all(&app, targets, Action::Stop).await
}

/// Removes a stopped container without force, so the engine refuses it if it was
/// started meanwhile. Its volumes stay.
async fn remove(docker: &Docker, container: &Container) -> AppResult<()> {
    let options = RemoveContainerOptionsBuilder::default()
        .force(false)
        .v(false)
        .build();
    docker
        .remove_container(&container.id, Some(options))
        .await
        .map_err(|e| AppError::docker_on("error.container.remove", &container.name, e))
}

/// Removes one unused container.
#[tauri::command]
pub async fn container_remove(app: AppHandle, id: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    let container = list
        .find(&id)
        .filter(|c| c.unused)
        .ok_or_else(|| AppError::t("error.container.missing", &[]))?;
    let result = remove(&docker, container).await;
    let _ = refresh(&app).await;
    result
}

/// Removes every unused container. Stopped containers of compose projects stay, which
/// is why this is not the engine's own prune.
#[tauri::command]
pub async fn containers_prune(app: AppHandle) -> AppResult<PruneSummary> {
    let docker = app.state::<Engine>().docker()?;
    let options = ListContainersOptionsBuilder::default()
        .all(true)
        .size(true)
        .build();
    let unused: Vec<(Container, i64)> = docker
        .list_containers(Some(options))
        .await
        .map_err(|e| AppError::docker("error.containers.list", e))?
        .into_iter()
        .map(|summary| {
            let size = summary.size_rw.unwrap_or(0);
            (Container::from(summary), size)
        })
        .filter(|(container, _)| container.unused)
        .collect();
    let results = join_all(unused.iter().map(|(c, _)| remove(&docker, c))).await;
    let _ = refresh(&app).await;
    results.into_iter().collect::<AppResult<Vec<()>>>()?;
    Ok(PruneSummary {
        count: unused.len(),
        size: unused.iter().map(|(_, size)| size).sum(),
        at_least: false,
    })
}

#[cfg(test)]
pub mod tests {
    use bollard::models::{ContainerSummaryStateEnum, PortSummary, PortSummaryTypeEnum};

    use super::*;

    pub fn container(name: &str, project: Option<&str>, running: bool) -> Container {
        Container {
            id: format!("id-{name}"),
            name: name.into(),
            image: "img".into(),
            image_id: "sha256:1".into(),
            state: if running { "running" } else { "exited" }.into(),
            status: String::new(),
            running,
            ports: vec![],
            project: project.map(Into::into),
            service: None,
            legacy_compose: false,
            unused: project.is_none() && !running,
            created: 0,
            volumes: vec![],
            networks: vec![],
        }
    }

    #[test]
    fn containers_are_grouped_by_project_with_standalone_last() {
        let list = build_list(vec![
            container("solo", None, true),
            container("web-2", Some("web"), false),
            container("api-1", Some("api"), true),
            container("web-1", Some("web"), true),
        ]);
        let projects: Vec<_> = list.groups.iter().map(|g| g.project.clone()).collect();
        assert_eq!(projects, [Some("api".into()), Some("web".into()), None]);
        let web = &list.groups[1];
        assert_eq!(web.containers[0].name, "web-1");
        assert_eq!((web.running, web.containers.len()), (1, 2));
        assert_eq!((list.running, list.total), (3, 4));
    }

    #[test]
    fn summaries_become_containers_with_unique_ports() {
        let port = |ip: &str| PortSummary {
            ip: Some(ip.into()),
            private_port: 80,
            public_port: Some(8080),
            typ: Some(PortSummaryTypeEnum::TCP),
        };
        let summary = ContainerSummary {
            id: Some("abc".into()),
            names: Some(vec!["/divan-app-1".into()]),
            state: Some(ContainerSummaryStateEnum::RUNNING),
            ports: Some(vec![port("0.0.0.0"), port("::")]),
            labels: Some(HashMap::from([
                (PROJECT_LABEL.to_string(), "divan".to_string()),
                (SERVICE_LABEL.to_string(), "app".to_string()),
            ])),
            ..ContainerSummary::default()
        };
        let container = Container::from(summary);
        assert_eq!(container.name, "divan-app-1");
        assert!(container.running);
        assert_eq!(container.ports.len(), 1);
        assert_eq!(container.ports[0].protocol, "tcp");
        assert_eq!(container.project.as_deref(), Some("divan"));
        assert_eq!(container.service.as_deref(), Some("app"));
    }

    #[test]
    fn noisy_events_do_not_refresh() {
        let container = Some(EventMessageTypeEnum::CONTAINER);
        assert!(effect_of(container, "start").containers);
        assert!(effect_of(container, "health_status: healthy").containers);
        assert_eq!(effect_of(container, "exec_start: sh"), Effect::default());
        assert!(effect_of(container, "destroy").images);
        assert!(effect_of(Some(EventMessageTypeEnum::IMAGE), "pull").images);
        assert!(effect_of(container, "create").volumes);
        assert!(effect_of(Some(EventMessageTypeEnum::NETWORK), "connect").networks);
        assert_eq!(
            effect_of(Some(EventMessageTypeEnum::VOLUME), "mount"),
            Effect::default()
        );
    }

    #[test]
    fn only_stopped_standalone_containers_are_unused() {
        let unused = |state, project: Option<&str>| {
            let labels = project.map(|p| HashMap::from([(PROJECT_LABEL.into(), p.into())]));
            Container::from(ContainerSummary {
                state: Some(state),
                labels,
                ..ContainerSummary::default()
            })
            .unused
        };
        assert!(unused(ContainerSummaryStateEnum::EXITED, None));
        assert!(unused(ContainerSummaryStateEnum::CREATED, None));
        assert!(!unused(ContainerSummaryStateEnum::PAUSED, None));
        assert!(!unused(ContainerSummaryStateEnum::RESTARTING, None));
        assert!(!unused(ContainerSummaryStateEnum::RUNNING, None));
        assert!(!unused(ContainerSummaryStateEnum::EXITED, Some("shop")));
    }

    #[test]
    fn the_compose_version_tells_the_old_tool_apart() {
        let legacy = |version: &str| {
            Container::from(ContainerSummary {
                labels: Some(HashMap::from([
                    (PROJECT_LABEL.into(), "shop".into()),
                    (COMPOSE_VERSION_LABEL.into(), version.into()),
                ])),
                ..ContainerSummary::default()
            })
            .legacy_compose
        };
        assert!(legacy("1.29.2"));
        assert!(!legacy("2.39.2"));
        assert!(!legacy("v5.0.1"));
        assert!(!legacy("10.1.0"));
    }

    #[test]
    fn a_failed_exit_without_a_stop_request_is_a_crash() {
        let mut watch = CrashWatch::default();
        let now = Instant::now();
        assert!(watch.observe("a", "die", Some("1"), now));
        assert!(!watch.observe("b", "die", Some("0"), now));
    }

    #[test]
    fn stopping_on_purpose_is_not_a_crash() {
        let mut watch = CrashWatch::default();
        let now = Instant::now();
        watch.observe("a", "kill", None, now);
        assert!(!watch.observe("a", "die", Some("137"), now + Duration::from_secs(10)));
        // The request is used up: a later crash is reported again.
        assert!(watch.observe("a", "die", Some("1"), now + Duration::from_secs(20)));
    }

    #[test]
    fn old_stop_requests_expire() {
        let mut watch = CrashWatch::default();
        let now = Instant::now();
        watch.observe("a", "stop", None, now);
        assert!(watch.observe(
            "a",
            "die",
            Some("2"),
            now + STOP_GRACE + Duration::from_secs(1)
        ));
    }

    #[test]
    fn reconnect_delay_doubles_up_to_a_cap_and_resets() {
        let mut backoff = Backoff::new();
        let delays: Vec<u64> = (0..7).map(|_| backoff.next_delay().as_secs()).collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 30, 30]);
        backoff.reset();
        assert_eq!(backoff.next_delay(), Backoff::FIRST);
    }

    #[test]
    fn group_actions_pick_the_right_containers() {
        let list = build_list(vec![
            container("a", Some("p"), true),
            container("b", Some("p"), false),
        ]);
        let group = &list.groups[0];
        let names =
            |targets: Vec<Container>| targets.into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(group_targets(group, Action::Start)), ["b"]);
        assert_eq!(names(group_targets(group, Action::Stop)), ["a"]);
        assert_eq!(names(group_targets(group, Action::Restart)), ["a"]);
        let idle = build_list(vec![container("c", Some("q"), false)]);
        assert_eq!(
            names(group_targets(&idle.groups[0], Action::Restart)),
            ["c"]
        );
    }
}
