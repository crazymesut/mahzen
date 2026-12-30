//! Networks: the list with usage, removing one, and cleaning up unused ones.

use bollard::Docker;
use bollard::models::Network as DockerNetwork;
use bollard::query_parameters::ListNetworksOptions;
use futures_util::future::join_all;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::containers::{ContainerList, Users};
use crate::engine::Engine;
use crate::error::{AppError, AppResult};

pub const LIST_EVENT: &str = "networks:list";

/// Networks the engine makes for itself and does not let go.
const SYSTEM: [&str; 6] = [
    "bridge",
    "host",
    "none",
    "nat",
    "ingress",
    "docker_gwbridge",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub subnet: Option<String>,
    /// One of Docker's own networks, which cannot be removed.
    pub system: bool,
    #[serde(flatten)]
    pub users: Users,
}

impl Network {
    fn unused(&self) -> bool {
        !self.system && self.users.used_by.is_empty()
    }
}

pub fn build_list(networks: Vec<DockerNetwork>, containers: &ContainerList) -> Vec<Network> {
    let mut list: Vec<Network> = networks
        .into_iter()
        .map(|network| {
            let name = network.name.unwrap_or_default();
            Network {
                id: network.id.unwrap_or_default(),
                driver: network.driver.unwrap_or_default(),
                subnet: network
                    .ipam
                    .and_then(|ipam| ipam.config)
                    .unwrap_or_default()
                    .into_iter()
                    .find_map(|config| config.subnet),
                system: SYSTEM.contains(&name.as_str()),
                users: Users::of(
                    containers
                        .containers()
                        .filter(|c| c.networks.contains(&name)),
                ),
                name,
            }
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// Networks and containers are always listed fresh: deletions are decided on this.
async fn fetch(docker: &Docker) -> AppResult<Vec<Network>> {
    let networks = docker
        .list_networks(None::<ListNetworksOptions>)
        .await
        .map_err(|e| AppError::docker("error.networks.list", e))?;
    let containers = crate::containers::fetch(docker).await?;
    Ok(build_list(networks, &containers))
}

pub async fn refresh(app: &AppHandle) -> AppResult<Vec<Network>> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    let _ = app.emit(LIST_EVENT, &list);
    Ok(list)
}

pub fn clear(app: &AppHandle) {
    let _ = app.emit(LIST_EVENT, Vec::<Network>::new());
}

async fn remove(docker: &Docker, network: &Network) -> AppResult<()> {
    docker
        .remove_network(&network.id)
        .await
        .map_err(|e| AppError::docker_on("error.network.remove", &network.name, e))
}

#[tauri::command]
pub async fn networks_list(app: AppHandle) -> Vec<Network> {
    refresh(&app).await.unwrap_or_default()
}

/// Removes an unused network. The engine only refuses networks with *running*
/// containers, so stopped ones are checked here: without it they could not start again.
#[tauri::command]
pub async fn network_remove(app: AppHandle, id: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    let network = list
        .iter()
        .find(|n| n.id == id && n.unused())
        .ok_or_else(|| AppError::t("error.network.missing", &[]))?;
    let result = remove(&docker, network).await;
    let _ = refresh(&app).await;
    result
}

/// Removes every network no container is on and returns how many. The engine's own
/// prune would also take the networks of stopped compose projects.
#[tauri::command]
pub async fn networks_prune(app: AppHandle) -> AppResult<usize> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker).await?;
    let results = join_all(
        list.iter()
            .filter(|n| n.unused())
            .map(|n| remove(&docker, n)),
    )
    .await;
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

    #[test]
    fn networks_of_stopped_containers_and_system_networks_are_not_unused() {
        let network = |name: &str| DockerNetwork {
            id: Some(format!("id-{name}")),
            name: Some(name.into()),
            ..DockerNetwork::default()
        };
        let containers = container_list(vec![Container {
            networks: vec!["shop_default".into()],
            ..container("shop-app-1", Some("shop"), false)
        }]);
        let list = build_list(
            vec![network("shop_default"), network("host"), network("old")],
            &containers,
        );
        let unused: Vec<_> = list
            .iter()
            .filter(|n| n.unused())
            .map(|n| n.name.as_str())
            .collect();
        assert_eq!(unused, ["old"]);
        assert_eq!(list[2].users.projects, ["shop"]);
    }
}
