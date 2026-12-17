//! Errors shown to the user. Every message says what happened and what to do next.
//! Messages are translated when the error is created.

use std::fmt;

use bollard::errors::Error as DockerError;
use serde::{Serialize, Serializer};

use crate::i18n::t;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError(String);

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    /// An error with an already translated message.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// Translates `key` with `args` into the message.
    pub fn t(key: &str, args: &[(&str, &str)]) -> Self {
        Self(t(key, args))
    }

    /// A Docker API error with what we were doing: "<what failed>: <why>. <what to do>"
    pub fn docker(context_key: &str, error: DockerError) -> Self {
        Self(format!(
            "{}: {}",
            t(context_key, &[]),
            describe_docker_error(&error)
        ))
    }

    /// Like [`AppError::docker`], naming the object the action was about.
    pub fn docker_on(context_key: &str, name: &str, error: DockerError) -> Self {
        Self(format!(
            "{}: {}",
            t(context_key, &[("name", name)]),
            describe_docker_error(&error)
        ))
    }

    pub fn engine_off() -> Self {
        Self::t("error.engineOff", &[])
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl From<tauri::Error> for AppError {
    fn from(error: tauri::Error) -> Self {
        Self::t("error.window", &[("reason", &error.to_string())])
    }
}

/// Explains the cause of a Docker error and how to fix it.
pub fn describe_docker_error(error: &DockerError) -> String {
    match error {
        DockerError::DockerResponseServerError {
            status_code,
            message,
        } => describe_server_error(*status_code, message),
        DockerError::RequestTimeoutError => t("error.docker.timeout", &[]),
        DockerError::SocketNotFoundError(path) => t("error.docker.noSocket", &[("path", path)]),
        DockerError::IOError { .. }
        | DockerError::HyperResponseError { .. }
        | DockerError::HyperLegacyError { .. } => t("error.docker.unreachable", &[]),
        other => t("error.docker.unexpected", &[("reason", &other.to_string())]),
    }
}

fn describe_server_error(status: u16, message: &str) -> String {
    let message = message.trim();
    match status {
        404 => t("error.docker.notFound", &[("reason", message)]),
        409 => t("error.docker.conflict", &[("reason", message)]),
        _ if message.is_empty() => t("error.docker.status", &[("status", &status.to_string())]),
        _ => t("error.docker.server", &[("reason", message)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Locale, set_locale};

    #[test]
    fn server_errors_keep_the_daemon_message() {
        set_locale(Locale::En);
        let error = DockerError::DockerResponseServerError {
            status_code: 409,
            message: "conflict: unable to remove repository reference".into(),
        };
        let text = AppError::docker("error.images.prune", error).to_string();
        assert!(text.contains("conflict: unable to remove repository reference"));
        assert!(!text.contains("error."), "untranslated key in {text}");
    }

    #[test]
    fn errors_serialize_as_plain_strings() {
        let json = serde_json::to_string(&AppError::new("Failed.")).unwrap();
        assert_eq!(json, "\"Failed.\"");
    }
}
