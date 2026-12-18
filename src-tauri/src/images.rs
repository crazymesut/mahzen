//! Images: the list with usage, removing one, and cleaning up unused ones.

use std::collections::HashMap;
use std::sync::Mutex;

use bollard::Docker;
use bollard::errors::Error as DockerError;
use bollard::models::ImageSummary;
use bollard::query_parameters::{
    ListImagesOptionsBuilder, PruneImagesOptionsBuilder, RemoveImageOptionsBuilder,
    TagImageOptionsBuilder,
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
    /// Bytes in layers other images share; `None` when the engine did not say.
    #[serde(skip)]
    pub shared_size: Option<i64>,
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
    /// `size` is a floor: layers the deleted images share only with each other are
    /// freed too but not counted. When `false` it is the sum of the image sizes, which
    /// counts shared layers more than once (or, after a prune, the space freed).
    pub at_least: bool,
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
                shared_size: (summary.shared_size >= 0).then_some(summary.shared_size),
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

async fn list_images(docker: &Docker, shared_size: bool) -> AppResult<Vec<ImageSummary>> {
    let options = ListImagesOptionsBuilder::default()
        .all(false)
        .shared_size(shared_size)
        .build();
    docker
        .list_images(Some(options))
        .await
        .map_err(|e| AppError::docker("error.images.list", e))
}

/// The list for display. Usage needs every container, so they are listed fresh; if
/// that fails the last known list still gives a useful picture.
async fn fetch(docker: &Docker, app: &AppHandle) -> AppResult<ImageList> {
    let summaries = list_images(docker, false).await?;
    let containers = crate::containers::fetch(docker)
        .await
        .unwrap_or_else(|_| app.state::<Live>().list());
    Ok(build_list(summaries, containers.containers()))
}

/// The list to decide deletions on: containers are always listed fresh, and when that
/// fails so does this, because a stale list could call a used image unused.
async fn fetch_fresh(docker: &Docker, shared_size: bool) -> AppResult<ImageList> {
    let summaries = list_images(docker, shared_size).await?;
    let containers = crate::containers::fetch(docker).await?;
    Ok(build_list(summaries, containers.containers()))
}

/// What a prune would free, as well as can be told without deleting anything.
pub fn prune_estimate(list: &ImageList) -> PruneSummary {
    let unused: Vec<&Image> = list
        .images
        .iter()
        .filter(|i| i.used_by.is_empty())
        .collect();
    let unique: Option<i64> = unused
        .iter()
        .map(|i| i.shared_size.map(|shared| (i.size - shared).max(0)))
        .sum();
    PruneSummary {
        count: unused.len(),
        size: unique.unwrap_or(list.unused_size),
        at_least: unique.is_some(),
    }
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

/// The engine calls that removing an image makes; a trait so tests can stand in for
/// the engine.
trait ImageStore {
    /// Removes a reference without force: a tag goes alone while the image has other
    /// references; the image itself goes with its last one, unless a container uses it.
    async fn remove(&self, reference: &str) -> Result<(), DockerError>;
    async fn tag(&self, id: &str, reference: &str) -> Result<(), DockerError>;
}

impl ImageStore for Docker {
    async fn remove(&self, reference: &str) -> Result<(), DockerError> {
        let options = RemoveImageOptionsBuilder::default().force(false).build();
        self.remove_image(reference, Some(options), None)
            .await
            .map(|_| ())
    }

    async fn tag(&self, id: &str, reference: &str) -> Result<(), DockerError> {
        let (repo, tag) = split_reference(reference);
        let options = TagImageOptionsBuilder::default()
            .repo(repo)
            .tag(tag)
            .build();
        self.tag_image(id, Some(options)).await
    }
}

/// Removes an image without force, so the engine still refuses it if a container
/// started using it after our check. Several tags cannot go in one call without force,
/// so the others are untagged first and the main one last; if the last step fails the
/// removed tags are put back, leaving the image as it was.
async fn remove_unforced(store: &impl ImageStore, image: &Image) -> Result<(), DockerError> {
    let Some((main, others)) = image.tags.split_first() else {
        return store.remove(&image.id).await;
    };
    let mut untagged: Vec<&String> = Vec::new();
    for tag in others.iter().chain(std::iter::once(main)) {
        if let Err(error) = store.remove(tag).await {
            for removed in untagged {
                let _ = store.tag(&image.id, removed).await;
            }
            return Err(error);
        }
        untagged.push(tag);
    }
    Ok(())
}

/// Splits `registry:5000/app:1.2` into `registry:5000/app` and `1.2`.
fn split_reference(reference: &str) -> (&str, &str) {
    match reference.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => (repo, tag),
        _ => (reference, "latest"),
    }
}

/// Removes an image, refusing images that containers still use.
#[tauri::command]
pub async fn image_remove(app: AppHandle, id: String) -> AppResult<()> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch_fresh(&docker, false).await?;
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
    let result = remove_unforced(&docker, image).await;
    let _ = refresh(&app).await;
    result
        .map(|_| ())
        .map_err(|e| AppError::docker_on("error.image.remove", &label, e))
}

#[tauri::command]
pub async fn images_prune_preview(app: AppHandle) -> AppResult<PruneSummary> {
    let docker = app.state::<Engine>().docker()?;
    let list = fetch_fresh(&docker, true).await?;
    Ok(prune_estimate(&list))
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
        at_least: false,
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

    /// Plays the engine: records every call and refuses the references in `in_use`,
    /// as Docker refuses the last reference of an image a container uses.
    #[derive(Default)]
    struct FakeEngine {
        in_use: Vec<&'static str>,
        calls: Mutex<Vec<String>>,
    }

    impl FakeEngine {
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl ImageStore for FakeEngine {
        async fn remove(&self, reference: &str) -> Result<(), DockerError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("remove {reference}"));
            if self.in_use.contains(&reference) {
                return Err(DockerError::DockerResponseServerError {
                    status_code: 409,
                    message: format!(
                        "conflict: unable to remove repository reference \"{reference}\" \
                         (must force) - container web-1 is using its referenced image"
                    ),
                });
            }
            Ok(())
        }

        async fn tag(&self, id: &str, reference: &str) -> Result<(), DockerError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("tag {id} {reference}"));
            Ok(())
        }
    }

    fn image(id: &str, tags: &[&str]) -> Image {
        let list = build_list(vec![summary(id, tags, 10)], std::iter::empty());
        list.images.into_iter().next().unwrap()
    }

    fn run<F: std::future::Future>(future: F) -> F::Output {
        tauri::async_runtime::block_on(future)
    }

    #[test]
    fn a_dangling_image_is_removed_by_id() {
        let engine = FakeEngine::default();
        run(remove_unforced(&engine, &image("sha256:c", &[NO_TAG]))).unwrap();
        assert_eq!(engine.calls(), ["remove sha256:c"]);
    }

    #[test]
    fn extra_tags_go_first_and_the_main_tag_last() {
        let engine = FakeEngine::default();
        let nginx = image("sha256:a", &["nginx:1.27", "nginx:latest", "web:prod"]);
        run(remove_unforced(&engine, &nginx)).unwrap();
        assert_eq!(
            engine.calls(),
            [
                "remove nginx:latest",
                "remove web:prod",
                "remove nginx:1.27"
            ]
        );
    }

    #[test]
    fn a_container_made_after_the_check_keeps_the_image_whole() {
        // Between our usage check and the removal a container started using the image:
        // the engine refuses the last reference and the tags already removed come back.
        let engine = FakeEngine {
            in_use: vec!["nginx:1.27"],
            ..FakeEngine::default()
        };
        let nginx = image("sha256:a", &["nginx:1.27", "nginx:latest", "web:prod"]);
        let error = run(remove_unforced(&engine, &nginx)).unwrap_err();
        assert!(error.to_string().contains("is using its referenced image"));
        assert_eq!(
            engine.calls(),
            [
                "remove nginx:latest",
                "remove web:prod",
                "remove nginx:1.27",
                "tag sha256:a nginx:latest",
                "tag sha256:a web:prod",
            ]
        );
    }

    #[test]
    fn a_dangling_image_in_use_is_refused_by_the_engine() {
        let engine = FakeEngine {
            in_use: vec!["sha256:c"],
            ..FakeEngine::default()
        };
        assert!(run(remove_unforced(&engine, &image("sha256:c", &[]))).is_err());
        assert_eq!(engine.calls(), ["remove sha256:c"]);
    }

    #[test]
    fn references_split_at_the_tag_not_the_registry_port() {
        assert_eq!(split_reference("nginx:1.27"), ("nginx", "1.27"));
        assert_eq!(
            split_reference("registry:5000/team/app:1.2"),
            ("registry:5000/team/app", "1.2")
        );
        assert_eq!(
            split_reference("registry:5000/app"),
            ("registry:5000/app", "latest")
        );
    }

    fn shared(id: &str, size: i64, shared_size: i64) -> ImageSummary {
        ImageSummary {
            shared_size,
            ..summary(id, &["x:1"], size)
        }
    }

    #[test]
    fn the_prune_estimate_does_not_count_shared_layers() {
        // Two unused images of 500 MB each, 400 MB of it a shared base: deleting them is
        // promised at least their own 100 + 100 MB, not 1000 MB.
        let containers = [container("web-1", "sha256:used", None)];
        let list = build_list(
            vec![
                shared("sha256:a", 500, 400),
                shared("sha256:b", 500, 400),
                shared("sha256:used", 900, 400),
            ],
            containers.iter(),
        );
        assert_eq!(
            prune_estimate(&list),
            PruneSummary {
                count: 2,
                size: 200,
                at_least: true
            }
        );
    }

    #[test]
    fn without_shared_sizes_the_estimate_is_the_plain_sum() {
        // Older engines answer -1: nothing is known about sharing.
        let list = build_list(
            vec![shared("sha256:a", 500, -1), shared("sha256:b", 300, 100)],
            std::iter::empty(),
        );
        assert_eq!(
            prune_estimate(&list),
            PruneSummary {
                count: 2,
                size: 800,
                at_least: false
            }
        );
    }

    #[test]
    fn short_ids_drop_the_digest_prefix() {
        assert_eq!(short_id("sha256:0123456789abcdef"), "0123456789ab");
    }
}
