//! Log windows: the last lines of one container or a whole compose project, then the
//! live stream. Lines reach the window in batches; streams stop when it closes.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::query_parameters::LogsOptionsBuilder;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::mpsc;

use crate::containers::{Container, Live};
use crate::engine::Engine;
use crate::error::{AppError, AppResult};
use crate::i18n::t;

pub const LINES_EVENT: &str = "logs:lines";
const TAIL: &str = "500";
const BATCH_INTERVAL: Duration = Duration::from_millis(60);
const BATCH_LIMIT: usize = 500;
/// Lines waiting for the window. When it falls behind, the streams wait instead of
/// queueing more: Docker keeps the logs, so nothing is lost and the container isn't slowed.
const QUEUE_LIMIT: usize = 4 * BATCH_LIMIT;
/// Longest unfinished line kept while waiting for its end; past this it is shown as it is.
const PARTIAL_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum LogTarget {
    Container { id: String },
    Group { project: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogSource {
    pub id: String,
    pub name: String,
    /// Short label shown before each line: the compose service, or the name.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogSession {
    pub title: String,
    pub sources: Vec<LogSource>,
    /// Source id whose tab opens first; `None` shows all.
    pub focus: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    /// Index into the session's sources.
    pub source: usize,
    /// RFC 3339 timestamp from Docker.
    pub time: Option<String>,
    pub level: Level,
    pub text: String,
}

struct Session {
    target: LogTarget,
    focus: Option<String>,
    tasks: Vec<JoinHandle<()>>,
}

#[derive(Default)]
pub struct Sessions {
    sessions: Mutex<HashMap<String, Session>>,
    counter: AtomicU32,
}

impl Sessions {
    fn stop(&self, label: &str) {
        if let Ok(mut sessions) = self.sessions.lock()
            && let Some(session) = sessions.get_mut(label)
        {
            for task in session.tasks.drain(..) {
                task.abort();
            }
        }
    }

    fn remove(&self, label: &str) {
        self.stop(label);
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.remove(label);
        }
    }
}

/// Guesses the level of a log line from common markers.
pub fn detect_level(text: &str) -> Level {
    let upper = text.to_uppercase();
    let has_word = |words: &[&str]| {
        words.iter().any(|word| {
            upper.match_indices(word).any(|(at, _)| {
                let before = upper[..at].chars().next_back();
                let after = upper[at + word.len()..].chars().next();
                let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric());
                boundary(before) && boundary(after)
            })
        })
    };
    if has_word(&[
        "ERROR",
        "ERR",
        "FATAL",
        "PANIC",
        "CRITICAL",
        "CRIT",
        "EMERG",
        "ALERT",
        "EXCEPTION",
        "TRACEBACK",
    ]) {
        Level::Error
    } else if has_word(&["WARN", "WARNING", "WRN"]) {
        Level::Warn
    } else {
        Level::Info
    }
}

/// Removes ANSI escape sequences (colors, cursor moves).
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.peek() == Some(&'[') {
            chars.next();
            // Parameters and intermediates, then one final byte in @..~.
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        } else {
            chars.next();
        }
    }
    out
}

/// Splits Docker's `timestamps=true` prefix from the message.
pub fn split_timestamp(line: &str) -> (Option<String>, &str) {
    match line.split_once(' ') {
        Some((stamp, rest))
            if stamp.len() >= 20 && stamp.as_bytes()[4] == b'-' && stamp.contains('T') =>
        {
            (Some(stamp.to_string()), rest)
        }
        _ => (None, line),
    }
}

pub fn parse_line(source: usize, raw: &str) -> LogLine {
    let raw = raw.strip_suffix('\r').unwrap_or(raw);
    let (time, text) = split_timestamp(raw);
    let text = strip_ansi(text);
    LogLine {
        source,
        time,
        level: detect_level(&text),
        text,
    }
}

fn session_sources(
    target: &LogTarget,
    containers: &[Container],
) -> AppResult<(String, Vec<LogSource>)> {
    let source = |c: &Container| LogSource {
        id: c.id.clone(),
        name: c.name.clone(),
        label: c.service.clone().unwrap_or_else(|| c.name.clone()),
    };
    match target {
        LogTarget::Container { id } => {
            let container = containers
                .iter()
                .find(|c| &c.id == id)
                .ok_or_else(|| AppError::t("error.container.missing", &[]))?;
            Ok((container.name.clone(), vec![source(container)]))
        }
        LogTarget::Group { project } => {
            let sources: Vec<_> = containers
                .iter()
                .filter(|c| &c.project == project)
                .map(source)
                .collect();
            if sources.is_empty() {
                return Err(AppError::t("error.container.missing", &[]));
            }
            let title = project
                .clone()
                .unwrap_or_else(|| t("group.standalone", &[]));
            Ok((title, sources))
        }
    }
}

fn current_containers(app: &AppHandle) -> Vec<Container> {
    app.state::<Live>().list().containers().cloned().collect()
}

/// Opens a log window for a container or a group.
#[tauri::command]
pub fn logs_open(app: AppHandle, target: LogTarget, focus: Option<String>) -> AppResult<()> {
    let (title, _) = session_sources(&target, &current_containers(&app))?;
    let sessions = app.state::<Sessions>();
    let label = format!("logs-{}", sessions.counter.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut map) = sessions.sessions.lock() {
        map.insert(
            label.clone(),
            Session {
                target,
                focus,
                tasks: Vec::new(),
            },
        );
    }
    let window =
        crate::views::open_logs(&app, &label, &t("logs.windowTitle", &[("name", &title)]))?;
    let closing_app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            closing_app.state::<Sessions>().remove(&label);
        }
    });
    Ok(())
}

/// Called by a log window once it is ready: describes the session and starts the
/// streams. Calling it again (a reload) restarts them.
#[tauri::command]
pub fn logs_subscribe(app: AppHandle, window: WebviewWindow) -> AppResult<LogSession> {
    let label = window.label().to_string();
    let sessions = app.state::<Sessions>();
    sessions.stop(&label);
    let (target, focus) = sessions
        .sessions
        .lock()
        .ok()
        .and_then(|map| map.get(&label).map(|s| (s.target.clone(), s.focus.clone())))
        .ok_or_else(|| AppError::t("error.logs.noSession", &[]))?;
    let (title, sources) = session_sources(&target, &current_containers(&app))?;
    let docker = app.state::<Engine>().docker()?;

    let (sender, receiver) = mpsc::channel(QUEUE_LIMIT);
    let mut tasks = vec![tauri::async_runtime::spawn(batch(
        app.clone(),
        label.clone(),
        receiver,
    ))];
    for (index, source) in sources.iter().enumerate() {
        tasks.push(tauri::async_runtime::spawn(stream(
            docker.clone(),
            source.id.clone(),
            index,
            sender.clone(),
        )));
    }
    if let Ok(mut map) = sessions.sessions.lock()
        && let Some(session) = map.get_mut(&label)
    {
        session.tasks = tasks;
    }
    Ok(LogSession {
        title,
        sources,
        focus,
    })
}

async fn stream(docker: Docker, id: String, source: usize, sender: mpsc::Sender<LogLine>) {
    let options = LogsOptionsBuilder::default()
        .follow(true)
        .stdout(true)
        .stderr(true)
        .timestamps(true)
        .tail(TAIL)
        .build();
    let mut logs = docker.logs(&id, Some(options));
    let mut splitter = LineSplitter::default();
    while let Some(Ok(output)) = logs.next().await {
        let bytes = match output {
            LogOutput::StdOut { message }
            | LogOutput::StdErr { message }
            | LogOutput::Console { message }
            | LogOutput::StdIn { message } => message,
        };
        for line in splitter.push(&String::from_utf8_lossy(&bytes)) {
            if sender.send(parse_line(source, &line)).await.is_err() {
                return;
            }
        }
    }
    if let Some(line) = splitter.finish() {
        let _ = sender.send(parse_line(source, &line)).await;
    }
}

/// Splits a log stream's chunks into lines. TTY containers send raw chunks, so the
/// unfinished last line is kept until it ends, or until it grows past `PARTIAL_LIMIT`
/// (a progress bar redrawn with `\r` never ends one).
#[derive(Default)]
struct LineSplitter {
    partial: String,
}

impl LineSplitter {
    /// Adds a chunk and returns the lines it completed, without their `\n`.
    fn push(&mut self, chunk: &str) -> Vec<String> {
        self.partial.push_str(chunk);
        let mut lines = Vec::new();
        if let Some(end) = self.partial.rfind('\n') {
            let rest = self.partial.split_off(end + 1);
            let done = std::mem::replace(&mut self.partial, rest);
            lines.extend(done[..end].split('\n').map(str::to_owned));
        }
        if self.partial.len() > PARTIAL_LIMIT {
            lines.push(std::mem::take(&mut self.partial));
        }
        lines
    }

    /// The unfinished last line, once the stream has ended.
    fn finish(self) -> Option<String> {
        (!self.partial.is_empty()).then_some(self.partial)
    }
}

/// Collects lines and sends them to the window at most every `BATCH_INTERVAL`.
async fn batch(app: AppHandle, label: String, mut receiver: mpsc::Receiver<LogLine>) {
    while let Some(first) = receiver.recv().await {
        let mut lines = vec![first];
        let deadline = tokio::time::Instant::now() + BATCH_INTERVAL;
        while lines.len() < BATCH_LIMIT {
            tokio::select! {
                line = receiver.recv() => match line {
                    Some(line) => lines.push(line),
                    None => break,
                },
                () = tokio::time::sleep_until(deadline) => break,
            }
        }
        if app.emit_to(label.as_str(), LINES_EVENT, &lines).is_err() {
            return;
        }
    }
}

/// Asks where to save and writes the visible log text there.
#[tauri::command]
pub async fn logs_save(app: AppHandle, name: String, text: String) -> AppResult<bool> {
    let file_name = format!("{}.log", sanitize_file_name(&name));
    let dialog_app = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title(t("logs.saveTitle", &[]))
            .set_file_name(file_name)
            .add_filter("Log", &["log", "txt"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| AppError::t("error.logs.save", &[("reason", &e.to_string())]))?;
    let Some(path) = chosen else {
        return Ok(false);
    };
    let path = path
        .into_path()
        .map_err(|e| AppError::t("error.logs.save", &[("reason", &e.to_string())]))?;
    tokio::fs::write(&path, text)
        .await
        .map_err(|e| AppError::t("error.logs.save", &[("reason", &e.to_string())]))?;
    Ok(true)
}

fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "mahzen".into()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_detected_from_markers() {
        assert_eq!(
            detect_level("2024/05/01 [error] 12#12: connect() failed"),
            Level::Error
        );
        assert_eq!(detect_level("level=warn msg=\"slow query\""), Level::Warn);
        assert_eq!(detect_level("WARNING: no swap limit support"), Level::Warn);
        assert_eq!(
            detect_level("Traceback (most recent call last):"),
            Level::Error
        );
        assert_eq!(detect_level("GET /errors 200"), Level::Info);
        assert_eq!(detect_level("terrible but fine"), Level::Info);
    }

    #[test]
    fn ansi_colors_are_removed() {
        assert_eq!(strip_ansi("\u{1b}[32mINFO\u{1b}[0m ready"), "INFO ready");
        assert_eq!(strip_ansi("plain"), "plain");
    }

    #[test]
    fn docker_timestamps_are_split_off() {
        let (time, text) = split_timestamp("2024-05-01T12:00:00.123456789Z hello world");
        assert_eq!(time.as_deref(), Some("2024-05-01T12:00:00.123456789Z"));
        assert_eq!(text, "hello world");
        assert_eq!(split_timestamp("no stamp here"), (None, "no stamp here"));
    }

    #[test]
    fn lines_are_parsed_whole() {
        let line = parse_line(2, "2024-05-01T12:00:00Z \u{1b}[31mERROR\u{1b}[0m boom\r");
        assert_eq!(line.source, 2);
        assert_eq!(line.text, "ERROR boom");
        assert_eq!(line.level, Level::Error);
    }

    #[test]
    fn chunks_are_split_into_lines() {
        let mut splitter = LineSplitter::default();
        assert_eq!(splitter.push("one\ntw"), ["one"]);
        assert_eq!(splitter.push("o\n\nthr"), ["two", ""]);
        assert!(splitter.push("ee").is_empty());
        assert_eq!(splitter.finish().as_deref(), Some("three"));
        assert_eq!(LineSplitter::default().finish(), None);
    }

    #[test]
    fn unfinished_lines_are_bounded() {
        let mut splitter = LineSplitter::default();
        let bar = "\r[####    ] 40%".repeat(PARTIAL_LIMIT / 10);
        let lines = splitter.push(&bar);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), bar.len());
        assert_eq!(splitter.push("done\n"), ["done"]);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(sanitize_file_name("divan/app 1"), "divan-app-1");
        assert_eq!(sanitize_file_name(""), "mahzen");
    }
}
