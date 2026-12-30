//! The Docker engine connection: finding a socket that answers, watching it every few
//! seconds, and starting or stopping the engine through its provider.

use std::path::Path;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

use bollard::Docker;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::error::{AppError, AppResult};
use crate::i18n::t;
use crate::platform::{self, Env};
use crate::providers::{self, ProviderInfo};
use crate::settings::SettingsStore;

pub const STATUS_EVENT: &str = "engine:status";

/// How often the engine is checked while the panel is open and nothing else wakes
/// the monitor.
const ACTIVE_POLL: Duration = Duration::from_secs(3);
/// The same while the panel is closed, to save battery. Opening the panel checks at
/// once, and a broken event stream wakes the monitor, so a stopped engine still shows
/// up quickly; only an engine started outside the app may take this long to appear.
const IDLE_POLL: Duration = Duration::from_secs(20);
/// A socket that does not answer within this time counts as down.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// Timeout for ordinary API requests (streams are not affected).
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const START_LIMIT: Duration = Duration::from_secs(180);
const STOP_LIMIT: Duration = Duration::from_secs(90);

/// A live connection to an engine.
#[derive(Clone)]
pub struct Connection {
    pub docker: Docker,
    /// The address it was reached on, e.g. `unix:///…/docker.sock`.
    pub host: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineState {
    Running,
    Stopped,
    Starting,
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub state: EngineState,
    pub version: Option<String>,
    /// Socket for display, e.g. `~/.colima/default/docker.sock`.
    pub socket: Option<String>,
    /// The provider the switch controls; `None` when nothing is installed.
    pub provider: Option<ProviderRef>,
    /// Why the last start/stop failed.
    pub error: Option<String>,
}

impl Default for EngineStatus {
    fn default() -> Self {
        Self {
            state: EngineState::Stopped,
            version: None,
            socket: None,
            provider: None,
            error: None,
        }
    }
}

pub struct Engine {
    env: Env,
    connection: RwLock<Option<Connection>>,
    status: Mutex<EngineStatus>,
    transition: Mutex<Option<EngineState>>,
    last_error: Mutex<Option<String>>,
    /// Serializes checks so the monitor and a start/stop never race.
    check_lock: tokio::sync::Mutex<()>,
    wake: Notify,
}

impl Engine {
    pub fn new(env: Env) -> Self {
        Self {
            env,
            connection: RwLock::new(None),
            status: Mutex::new(EngineStatus::default()),
            transition: Mutex::new(None),
            last_error: Mutex::new(None),
            check_lock: tokio::sync::Mutex::new(()),
            wake: Notify::new(),
        }
    }

    pub fn env(&self) -> &Env {
        &self.env
    }

    pub fn connection(&self) -> Option<Connection> {
        self.connection.read().ok().and_then(|c| c.clone())
    }

    /// The Docker client, or an "engine is off" error.
    pub fn docker(&self) -> AppResult<Docker> {
        self.connection()
            .map(|c| c.docker)
            .ok_or_else(AppError::engine_off)
    }

    pub fn status(&self) -> EngineStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Asks the monitor to check right away instead of waiting for the next tick.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    fn set_connection(&self, connection: Option<Connection>) {
        if let Ok(mut current) = self.connection.write() {
            *current = connection;
        }
    }

    fn transition(&self) -> Option<EngineState> {
        self.transition.lock().ok().and_then(|t| *t)
    }

    fn set_transition(&self, state: Option<EngineState>) {
        if let Ok(mut transition) = self.transition.lock() {
            *transition = state;
        }
    }

    fn set_error(&self, error: Option<String>) {
        if let Ok(mut last) = self.last_error.lock() {
            *last = error;
        }
    }
}

pub fn spawn_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            check(&app).await;
            let engine = app.state::<Engine>();
            let interval = poll_interval(crate::panel::is_open(&app));
            tokio::select! {
                () = tokio::time::sleep(interval) => {}
                () = engine.wake.notified() => {}
            }
        }
    });
}

fn poll_interval(panel_open: bool) -> Duration {
    if panel_open { ACTIVE_POLL } else { IDLE_POLL }
}

/// Checks the engine once: keeps a connection that still answers, otherwise looks
/// for one, and tells the rest of the app when the engine came or went.
///
/// When a provider is picked in the settings, the engine is that provider's: its own
/// socket comes first, and sockets of other providers are never used, so two engines
/// running side by side (Colima and OrbStack) cannot be mistaken for each other.
pub async fn check(app: &AppHandle) {
    let engine = app.state::<Engine>();
    let _guard = engine.check_lock.lock().await;

    let settings = app.state::<SettingsStore>().get();
    let providers = providers::list(&engine.env, &settings);
    let pinned = settings
        .provider
        .as_deref()
        .and_then(|id| providers.iter().find(|p| p.id == id));
    let allowed = |host: &str| pinned.is_none_or(|p| providers::may_serve(p, &providers, host));

    let previous = engine.connection();
    let current = select(
        &engine.env,
        previous.clone(),
        pinned.map(|p| p.host.as_str()),
        &allowed,
    )
    .await;
    let changed = previous.as_ref().map(|c| &c.host) != current.as_ref().map(|c| &c.host);
    engine.set_connection(current.clone());
    // Publish first: loading the lists below can take a few seconds.
    publish(app);
    if changed {
        crate::containers::on_connection_changed(app, current.map(|c| c.docker)).await;
    }
}

/// Recomputes the status and emits it when it changed.
pub fn publish(app: &AppHandle) {
    let engine = app.state::<Engine>();
    let settings = app.state::<SettingsStore>().get();
    let providers = providers::list(&engine.env, &settings);
    let connection = engine.connection();
    let provider = providers::choose(
        &providers,
        settings.provider.as_deref(),
        connection.as_ref().map(|c| c.host.as_str()),
    )
    .map(|p| ProviderRef {
        id: p.id.clone(),
        name: p.name.clone(),
    });
    let state = engine.transition().unwrap_or(if connection.is_some() {
        EngineState::Running
    } else {
        EngineState::Stopped
    });
    let status = EngineStatus {
        state,
        version: connection.as_ref().and_then(|c| c.version.clone()),
        socket: connection
            .as_ref()
            .map(|c| providers::display_host(&c.host, &engine.env)),
        provider,
        error: engine.last_error.lock().ok().and_then(|e| e.clone()),
    };
    let changed = match engine.status.lock() {
        Ok(mut current) if *current != status => {
            *current = status.clone();
            true
        }
        _ => false,
    };
    if changed {
        let _ = app.emit(STATUS_EVENT, &status);
    }
}

async fn answers(docker: &Docker) -> bool {
    matches!(
        tokio::time::timeout(PROBE_TIMEOUT, docker.ping()).await,
        Ok(Ok(_))
    )
}

/// Picks the connection to use: the preferred provider's engine when it answers, else
/// the current connection while it still answers and is allowed, else the first allowed
/// socket candidate that answers.
async fn select(
    env: &Env,
    previous: Option<Connection>,
    preferred: Option<&str>,
    allowed: &impl Fn(&str) -> bool,
) -> Option<Connection> {
    if let Some(host) = preferred
        && previous.as_ref().is_none_or(|c| c.host != host)
        && let Some(connection) = try_host(host).await
    {
        return Some(connection);
    }
    if let Some(connection) = previous.filter(|c| allowed(&c.host))
        && answers(&connection.docker).await
    {
        return Some(connection);
    }
    let mut hosts: Vec<String> = preferred.map(str::to_string).into_iter().collect();
    for candidate in platform::socket_candidates(env) {
        if !hosts.contains(&candidate.host) {
            hosts.push(candidate.host);
        }
    }
    for host in hosts.iter().filter(|h| allowed(h)) {
        if let Some(connection) = try_host(host).await {
            return Some(connection);
        }
    }
    None
}

/// Connects to an address, skipping unix sockets whose file is missing.
async fn try_host(host: &str) -> Option<Connection> {
    if let Some(path) = host.strip_prefix("unix://")
        && !Path::new(path).exists()
    {
        return None;
    }
    connect(host).await
}

async fn connect(host: &str) -> Option<Connection> {
    let docker = Docker::connect_with_host(host)
        .ok()?
        .with_timeout(REQUEST_TIMEOUT);
    // Older engines reject the client's newer API version; agree on a common one.
    let docker = tokio::time::timeout(PROBE_TIMEOUT, docker.negotiate_version())
        .await
        .ok()?
        .ok()?;
    let version = tokio::time::timeout(PROBE_TIMEOUT, docker.version())
        .await
        .ok()?
        .ok()?;
    Some(Connection {
        docker,
        host: host.to_string(),
        version: version.version,
    })
}

fn chosen_provider(app: &AppHandle) -> AppResult<ProviderInfo> {
    let engine = app.state::<Engine>();
    let settings = app.state::<SettingsStore>().get();
    let providers = providers::list(&engine.env, &settings);
    let connection = engine.connection();
    providers::choose(
        &providers,
        settings.provider.as_deref(),
        connection.as_ref().map(|c| c.host.as_str()),
    )
    .cloned()
    .ok_or_else(|| AppError::t("error.provider.none", &[]))
}

#[tauri::command]
pub fn engine_status(app: AppHandle) -> EngineStatus {
    app.state::<Engine>().status()
}

/// Checks the engine now and refreshes the lists (the panel's refresh button).
#[tauri::command]
pub async fn engine_refresh(app: AppHandle) {
    check(&app).await;
    if app.state::<Engine>().connection().is_some() {
        let _ = crate::containers::refresh(&app).await;
        let _ = crate::images::refresh(&app).await;
        let _ = crate::volumes::refresh(&app).await;
        let _ = crate::networks::refresh(&app).await;
    }
}

/// Starts (`on`) or stops the engine through the chosen provider. Returns at once;
/// the status shows `starting`/`stopping` until the engine is up or down.
#[tauri::command]
pub fn engine_toggle(app: AppHandle, on: bool) -> AppResult<()> {
    let engine = app.state::<Engine>();
    if engine.transition().is_some() {
        return Ok(());
    }
    let provider = chosen_provider(&app)?;
    engine.set_error(None);
    engine.set_transition(Some(if on {
        EngineState::Starting
    } else {
        EngineState::Stopping
    }));
    publish(&app);

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = switch(&app, &provider, on).await;
        let engine = app.state::<Engine>();
        engine.set_transition(None);
        engine.set_error(result.err());
        engine.wake();
        publish(&app);
    });
    Ok(())
}

async fn switch(app: &AppHandle, provider: &ProviderInfo, on: bool) -> Result<(), String> {
    let command = if on { &provider.start } else { &provider.stop };
    let env = app.state::<Engine>().env.clone();
    providers::run(command, &env).await?;

    // Some commands return before the engine is up or down (`open -a Docker`).
    // Only this provider's engine counts: another one still running (or coming up)
    // must not make a stop look stuck or a start look done.
    let settings = app.state::<SettingsStore>().get();
    let providers = providers::list(&env, &settings);
    let limit = if on { START_LIMIT } else { STOP_LIMIT };
    let deadline = Instant::now() + limit;
    loop {
        check(app).await;
        let serving = app
            .state::<Engine>()
            .connection()
            .is_some_and(|c| providers::may_serve(provider, &providers, &c.host));
        if serving == on {
            return Ok(());
        }
        if Instant::now() >= deadline {
            let key = if on {
                "error.engine.startTimeout"
            } else {
                "error.engine.stopTimeout"
            };
            return Err(t(
                key,
                &[
                    ("provider", &provider.name),
                    ("seconds", &limit.as_secs().to_string()),
                ],
            ));
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
