//! Volumes: the list with usage, removing one, and cleaning up unused ones.
//! Sizes are slow to measure and come separately, with the disk usage (`disk.rs`).

use bollard::Docker;
use bollard::models::Volume as DockerVolume;
use bollard::query_parameters::{ListVolumesOptions, RemoveVolumeOptionsBuilder};
use futures_util::future::join_all;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::containers::{ContainerList, Users};
use crate::engine::Engine;
use crate::error::{AppError, AppResult};

pub const LIST_EVENT: &str = "volumes:list";

/// Docker marks the volumes it made without a name with this label.
const ANONYMOUS_LABEL: &str = "com.docker.volume.anonymous";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub name: String,
    pub driver: String,
    pub anonymous: bool,
    #[serde(flatten)]
    pub users: Users,
}

/// Engines before 23 do not label anonymous volumes; their names are 64 hex digits.
fn is_anonymous(volume: &DockerVolume) -> bool {
    volume.labels.contains_key(ANONYMOUS_LABEL)
        || (volume.name.len() == 64 && volume.name.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn build_list(volumes: Vec<DockerVolume>, containers: &ContainerList) -> Vec<Volume> {
    let mut list: Vec<Volume> = volumes
        .into_iter()
        .map(|volume| Volume {
            anonymous: is_anonymous(&volume),
            users: Users::of(
                containers
                    .containers()
                    .filter(|c| c.volumes.contains(&volume.name)),
            ),
            name: volume.name,
            driver: volume.driver,
        })
        .collect();
    // Anonymous volumes last: their names say nothing.
    list.sort_by(|a, b| (a.anonymous, &a.name).cmp(&(b.anonymous, &b.name)));
    list
}

/// Volumes and containers are always listed fresh: deletions are decided on this.
async fn fetch(docker: &Docker) -> AppResult<Vec<Volume>> {
    let response = docker
        .list_volumes(None::<ListVolumesOptions>)
        .await
        .map_err(|e| AppError::docker("error.volumes.list", e))?;
    let containers = crate::containers::fetch(docker).await?;
    Ok(build_list(
        response.volumes.unwrap_or_default(),
        &containers,
    ))
}

pub async fn refresh(app: &AppHandle) -> AppResult<Vec<Volume>> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    let _ = app.emit(LIST_EVENT, &list);
    Ok(list)
}

pub fn clear(app: &AppHandle) {
    let _ = app.emit(LIST_EVENT, Vec::<Volume>::new());
}

/// Removes a volume without force; the engine refuses it if a container uses it.
async fn remove(docker: &Docker, name: &str) -> AppResult<()> {
    let options = RemoveVolumeOptionsBuilder::default().force(false).build();
    docker
        .remove_volume(name, Some(options))
        .await
        .map_err(|e| AppError::docker_on("error.volume.remove", name, e))
}

#[tauri::command]
pub async fn volumes_list(app: AppHandle) -> Vec<Volume> {
    refresh(&app).await.unwrap_or_default()
}

#[tauri::command]
pub async fn volume_remove(app: AppHandle, name: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let result = remove(&docker, &name).await;
    let _ = refresh(&app).await;
    result
}

/// Removes the given volumes, which the user saw as unused and confirmed. Any that a
/// container uses by now are skipped. Returns how many were removed.
#[tauri::command]
pub async fn volumes_prune(app: AppHandle, names: Vec<String>) -> AppResult<usize> {
    let docker = app.state::<Engine>().docker()?;
    let unused: Vec<String> = fetch(&docker)
        .await?
        .into_iter()
        .filter(|v| v.users.used_by.is_empty() && names.contains(&v.name))
        .map(|v| v.name)
        .collect();
    let results = join_all(unused.iter().map(|name| remove(&docker, name))).await;
    let _ = refresh(&app).await;
    results
        .into_iter()
        .collect::<AppResult<Vec<()>>>()
        .map(|removed| removed.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::tests::container;
    use crate::containers::{Container, build_list as container_list};

    fn volume(name: &str) -> DockerVolume {
        DockerVolume {
            name: name.into(),
            driver: "local".into(),
            ..DockerVolume::default()
        }
    }

    #[test]
    fn volumes_know_their_containers_and_anonymous_ones_come_last() {
        let containers = container_list(vec![Container {
            volumes: vec!["shop_db".into()],
            // A stopped container still needs its data.
            ..container("shop-db-1", Some("shop"), false)
        }]);
        let anonymous = "0a".repeat(32);
        let list = build_list(
            vec![volume(&anonymous), volume("shop_db"), volume("old")],
            &containers,
        );
        let names: Vec<_> = list.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["old", "shop_db", &anonymous]);
        assert!(list[0].users.used_by.is_empty() && !list[0].anonymous);
        assert_eq!(list[1].users.used_by, ["shop-db-1"]);
        assert_eq!(list[1].users.projects, ["shop"]);
        assert!(list[2].anonymous);
    }
}
