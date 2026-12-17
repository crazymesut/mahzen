//! Images: the list with usage, removing one, and cleaning up unused ones.

use std::collections::HashMap;
use std::sync::Mutex;

use bollard::Docker;
use bollard::models::ImageSummary;
use bollard::query_parameters::{
    ListImagesOptionsBuilder, PruneImagesOptionsBuilder, RemoveImageOptionsBuilder,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::containers::{Container, Live};
use crate::engine::Engine;
use crate::error::{AppError, AppResult};

pub const LIST_EVENT: &str = "images:list";

const NO_TAG: &str = "<none>:<none>";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub id: String,
    /// First `repo:tag`; `None` for dangling images.
    pub name: Option<String>,
    pub tags: Vec<String>,
    pub size: i64,
    pub created: i64,
    /// Names of containers (running or not) made from this image.
    pub used_by: Vec<String>,
    /// Compose projects whose containers use the image, sorted.
    pub projects: Vec<String>,
    /// A container outside any compose project uses the image.
    pub standalone: bool,
    /// No tag at all: left behind by a rebuild or pull.
    pub dangling: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageList {
    pub images: Vec<Image>,
    pub total_size: i64,
    pub unused: usize,
    pub unused_size: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PruneSummary {
    pub count: usize,
    pub size: i64,
}

#[derive(Default)]
pub struct ImageCache(Mutex<ImageList>);

pub fn build_list<'a>(
    summaries: Vec<ImageSummary>,
    containers: impl Iterator<Item = &'a Container>,
) -> ImageList {
    let mut users: HashMap<&str, Vec<&Container>> = HashMap::new();
    for container in containers {
        users
            .entry(container.image_id.as_str())
            .or_default()
            .push(container);
    }
    let mut images: Vec<Image> = summaries
        .into_iter()
        .map(|summary| {
            let tags: Vec<String> = summary
                .repo_tags
                .into_iter()
                .filter(|tag| tag != NO_TAG)
                .collect();
            let containers = users
                .get(summary.id.as_str())
                .map_or(&[][..], Vec::as_slice);
            let mut used_by: Vec<String> = containers.iter().map(|c| c.name.clone()).collect();
            used_by.sort();
            let mut projects: Vec<String> = containers
                .iter()
                .filter_map(|c| c.project.clone())
                .collect();
            projects.sort();
            projects.dedup();
            Image {
                name: tags.first().cloned(),
                dangling: tags.is_empty(),
                tags,
                size: summary.size,
                created: summary.created,
                used_by,
                projects,
                standalone: containers.iter().any(|c| c.project.is_none()),
                id: summary.id,
            }
        })
        .collect();
    // In use first, then by name; dangling images last.
    images.sort_by(|a, b| {
        (a.dangling, a.used_by.is_empty(), &a.name).cmp(&(
            b.dangling,
            b.used_by.is_empty(),
            &b.name,
        ))
    });
    let unused: Vec<&Image> = images.iter().filter(|i| i.used_by.is_empty()).collect();
    ImageList {
        total_size: images.iter().map(|i| i.size).sum(),
        unused: unused.len(),
        unused_size: unused.iter().map(|i| i.size).sum(),
        images,
    }
}

async fn fetch(docker: &Docker, app: &AppHandle) -> AppResult<ImageList> {
    let options = ListImagesOptionsBuilder::default().all(false).build();
    let summaries = docker
        .list_images(Some(options))
        .await
        .map_err(|e| AppError::docker("error.images.list", e))?;
    // Usage needs every container, so list them fresh rather than trusting the cache.
    let containers = crate::containers::fetch(docker)
        .await
        .unwrap_or_else(|_| app.state::<Live>().list());
    Ok(build_list(summaries, containers.containers()))
}

pub async fn refresh(app: &AppHandle) -> AppResult<ImageList> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker, app).await?;
    store(app, list.clone());
    Ok(list)
}

pub fn clear(app: &AppHandle) {
    store(app, ImageList::default());
}

fn store(app: &AppHandle, list: ImageList) {
    let _ = app.emit(LIST_EVENT, &list);
    if let Ok(mut cache) = app.state::<ImageCache>().0.lock() {
        *cache = list;
    }
}

#[tauri::command]
pub async fn images_list(app: AppHandle) -> ImageList {
    if app.state::<Engine>().connection().is_none() {
        return ImageList::default();
    }
    refresh(&app).await.unwrap_or_default()
}

/// Removes an image, refusing images that containers still use.
#[tauri::command]
pub async fn image_remove(app: AppHandle, id: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker, &app).await?;
    let image = list
        .images
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| AppError::t("error.image.missing", &[]))?;
    let label = image.name.clone().unwrap_or_else(|| short_id(&image.id));
    if !image.used_by.is_empty() {
        return Err(AppError::t(
            "error.image.inUse",
            &[("name", &label), ("containers", &image.used_by.join(", "))],
        ));
    }
    // `force` lets an image with several tags go in one step; usage was checked above.
    let options = RemoveImageOptionsBuilder::default().force(true).build();
    let result = docker.remove_image(&image.id, Some(options), None).await;
    let _ = refresh(&app).await;
    result
        .map(|_| ())
        .map_err(|e| AppError::docker_on("error.image.remove", &label, e))
}

#[tauri::command]
pub async fn images_prune_preview(app: AppHandle) -> AppResult<PruneSummary> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch(&docker, &app).await?;
    Ok(PruneSummary {
        count: list.unused,
        size: list.unused_size,
    })
}

/// Removes every image no container uses.
#[tauri::command]
pub async fn images_prune(app: AppHandle) -> AppResult<PruneSummary> {
    let docker = app.state::<Engine>().docker()?;
    let mut filters = HashMap::new();
    // `dangling=false` widens the prune from untagged images to all unused ones.
    filters.insert("dangling", vec!["false"]);
    let options = PruneImagesOptionsBuilder::default()
        .filters(&filters)
        .build();
    let result = docker
        .prune_images(Some(options))
        .await
        .map_err(|e| AppError::docker("error.images.prune", e));
    let _ = refresh(&app).await;
    let response = result?;
    let count = response
        .images_deleted
        .unwrap_or_default()
        .iter()
        .filter(|item| item.deleted.is_some())
        .count();
    Ok(PruneSummary {
        count,
        size: response.space_reclaimed.unwrap_or(0),
    })
}

fn short_id(id: &str) -> String {
    id.trim_start_matches("sha256:").chars().take(12).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(id: &str, tags: &[&str], size: i64) -> ImageSummary {
        ImageSummary {
            id: id.into(),
            repo_tags: tags.iter().map(|t| t.to_string()).collect(),
            size,
            ..ImageSummary::default()
        }
    }

    fn container(name: &str, image_id: &str, project: Option<&str>) -> Container {
        Container {
            id: name.into(),
            name: name.into(),
            image: String::new(),
            image_id: image_id.into(),
            state: "exited".into(),
            status: String::new(),
            running: false,
            ports: vec![],
            project: project.map(Into::into),
            service: None,
            created: 0,
        }
    }

    #[test]
    fn usage_and_dangling_images_are_marked() {
        let containers = [
            container("web-1", "sha256:a", Some("shop")),
            container("web-2", "sha256:a", Some("blog")),
            container("proxy", "sha256:a", None),
            container("db-1", "sha256:a", Some("shop")),
        ];
        let list = build_list(
            vec![
                summary("sha256:c", &[NO_TAG], 30),
                summary("sha256:b", &["redis:7"], 20),
                summary("sha256:a", &["nginx:1.27", "nginx:latest"], 10),
            ],
            containers.iter(),
        );
        let names: Vec<_> = list.images.iter().map(|i| i.name.clone()).collect();
        assert_eq!(
            names,
            [Some("nginx:1.27".into()), Some("redis:7".into()), None]
        );
        assert_eq!(list.images[0].used_by, ["db-1", "proxy", "web-1", "web-2"]);
        assert_eq!(list.images[0].projects, ["blog", "shop"]);
        assert!(list.images[0].standalone);
        assert!(list.images[1].projects.is_empty() && !list.images[1].standalone);
        assert!(list.images[2].dangling);
        assert_eq!(
            (list.unused, list.unused_size, list.total_size),
            (2, 50, 60)
        );
    }

    #[test]
    fn short_ids_drop_the_digest_prefix() {
        assert_eq!(short_id("sha256:0123456789abcdef"), "0123456789ab");
    }
}
