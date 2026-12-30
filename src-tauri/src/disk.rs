//! Disk usage: what images, volumes, containers and the build cache take up and how
//! much of it can be freed. Measuring can take seconds, so it runs only on request.

use std::collections::HashMap;
use std::time::Duration;

use bollard::Docker;
use bollard::models::SystemDataUsageResponse;
use bollard::query_parameters::{DataUsageOptionsBuilder, PruneBuildOptionsBuilder};
use http_body_util::{BodyExt, Empty};
use hyper::body::Bytes;
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::engine::{Connection, Engine};
use crate::error::{AppError, AppResult};
use crate::images::{ImageList, PruneSummary, prune_estimate};

const LEGACY_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub count: usize,
    pub size: i64,
    /// How many of them the cleanup removes, and the space that frees.
    pub unused: usize,
    pub reclaimable: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    pub images: Share,
    pub volumes: Share,
    pub containers: Share,
    pub build_cache: Share,
    /// Size by volume name; volumes the engine could not measure are left out.
    pub volume_sizes: HashMap<String, i64>,
}

/// The engine's answer in the shape used before API 1.52. Newer answers are turned
/// into it; the items are the same in both.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Usage {
    layers_size: Option<i64>,
    containers: Option<Vec<ContainerItem>>,
    volumes: Option<Vec<VolumeItem>>,
    build_cache: Option<Vec<CacheItem>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct ContainerItem {
    id: String,
    size_rw: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct VolumeItem {
    name: String,
    usage_data: Option<VolumeUsage>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct VolumeUsage {
    /// -1 when unknown.
    size: i64,
    ref_count: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct CacheItem {
    size: i64,
    in_use: bool,
    /// Also part of an image, so already counted there.
    shared: bool,
}

fn items<T: for<'de> Deserialize<'de>>(values: Option<Vec<Value>>) -> Option<Vec<T>> {
    let values = values.unwrap_or_default();
    Some(
        values
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
    )
}

/// `None` when the engine is too old to answer in the new shape.
fn from_response(response: SystemDataUsageResponse) -> Option<Usage> {
    Some(Usage {
        layers_size: response.image_usage?.total_size,
        // Empty kinds may be left out of the answer.
        containers: items(response.container_usage.and_then(|u| u.items)),
        volumes: items(response.volume_usage.and_then(|u| u.items)),
        build_cache: items(response.build_cache_usage.and_then(|u| u.items)),
    })
}

fn summarize(usage: Usage, images: &ImageList, unused_containers: &[String]) -> DiskUsage {
    let image_prune = prune_estimate(images);
    let image_size = usage.layers_size.unwrap_or(images.total_size);
    let mut disk = DiskUsage {
        images: Share {
            count: images.images.len(),
            size: image_size,
            unused: image_prune.count,
            reclaimable: image_prune.size.min(image_size),
        },
        ..DiskUsage::default()
    };
    let add = |share: &mut Share, size: i64, unused: bool| {
        let size = size.max(0);
        share.count += 1;
        share.size += size;
        if unused {
            share.unused += 1;
            share.reclaimable += size;
        }
    };
    for item in usage.containers.unwrap_or_default() {
        let unused = unused_containers.contains(&item.id);
        add(&mut disk.containers, item.size_rw, unused);
    }
    for item in usage.volumes.unwrap_or_default() {
        let data = item.usage_data.unwrap_or(VolumeUsage {
            size: -1,
            ref_count: -1,
        });
        add(&mut disk.volumes, data.size, data.ref_count == 0);
        if data.size >= 0 {
            disk.volume_sizes.insert(item.name, data.size);
        }
    }
    for item in usage.build_cache.unwrap_or_default() {
        let size = if item.shared { 0 } else { item.size };
        add(&mut disk.build_cache, size, !item.in_use);
    }
    disk
}

async fn measure(connection: &Connection) -> AppResult<Usage> {
    let docker = &connection.docker;
    let options = DataUsageOptionsBuilder::default().verbose(true).build();
    let response = docker
        .df(Some(options))
        .await
        .map_err(|e| AppError::docker("error.disk.usage", e))?;
    if let Some(usage) = from_response(response) {
        return Ok(usage);
    }
    match tokio::time::timeout(LEGACY_TIMEOUT, legacy(connection)).await {
        Ok(Ok(usage)) => Ok(usage),
        Ok(Err(reason)) => Err(AppError::t("error.disk.legacy", &[("reason", &reason)])),
        Err(_) => Err(AppError::t("error.docker.timeout", &[])),
    }
}

/// Asks an engine older than API 1.52 directly: bollard drops the fields it answers with.
async fn legacy(connection: &Connection) -> Result<Usage, String> {
    let version = connection.docker.client_version();
    let path = format!(
        "/v{}.{}/system/df",
        version.major_version, version.minor_version
    );
    let host = connection.host.as_str();
    let body = if let Some(address) = host
        .strip_prefix("tcp://")
        .or_else(|| host.strip_prefix("http://"))
    {
        let address = address.trim_end_matches('/');
        let stream = tokio::net::TcpStream::connect(address).await;
        get(stream.map_err(|e| e.to_string())?, &path).await?
    } else {
        get(open_local(host).await?, &path).await?
    };
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

#[cfg(unix)]
async fn open_local(host: &str) -> Result<tokio::net::UnixStream, String> {
    let path = host.strip_prefix("unix://").ok_or(host)?;
    tokio::net::UnixStream::connect(path)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
async fn open_local(
    host: &str,
) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, String> {
    let path = host.strip_prefix("npipe://").ok_or(host)?;
    tokio::net::windows::named_pipe::ClientOptions::new()
        .open(path.replace('/', "\\"))
        .map_err(|e| e.to_string())
}

async fn get<S>(stream: S, path: &str) -> Result<Bytes, String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| e.to_string())?;
    // Ends by itself once the sender is dropped.
    tauri::async_runtime::spawn(connection);
    let request = hyper::Request::get(path)
        .header("host", "docker")
        .body(Empty::<Bytes>::new())
        .map_err(|e| e.to_string())?;
    let response = sender
        .send_request(request)
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(response.status().to_string());
    }
    let body = response.into_body().collect().await;
    Ok(body.map_err(|e| e.to_string())?.to_bytes())
}

#[tauri::command]
pub async fn disk_usage(app: AppHandle) -> AppResult<DiskUsage> {
    let connection = app
        .state::<Engine>()
        .connection()
        .ok_or_else(AppError::engine_off)?;
    let usage = measure(&connection).await?;
    let images = crate::images::fetch_fresh(&connection.docker, true).await?;
    let containers = crate::containers::fetch(&connection.docker).await?;
    let unused: Vec<String> = containers
        .containers()
        .filter(|c| c.unused)
        .map(|c| c.id.clone())
        .collect();
    Ok(summarize(usage, &images, &unused))
}

/// Removes all build cache no build is using right now.
#[tauri::command]
pub async fn build_cache_prune(app: AppHandle) -> AppResult<PruneSummary> {
    let docker: Docker = app.state::<Engine>().docker()?;
    let options = PruneBuildOptionsBuilder::default().all(true).build();
    let response = docker
        .prune_build(Some(options))
        .await
        .map_err(|e| AppError::docker("error.build.prune", e))?;
    Ok(PruneSummary {
        count: response.caches_deleted.unwrap_or_default().len(),
        size: response.space_reclaimed.unwrap_or(0),
        at_least: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(usage: Usage) {
        let disk = summarize(usage, &ImageList::default(), &["c2".into()]);
        assert_eq!(disk.images.size, 900);
        assert_eq!(
            disk.containers,
            Share {
                count: 2,
                size: 30,
                unused: 1,
                reclaimable: 20
            }
        );
        // The unmeasured volume counts but has no size.
        assert_eq!(
            disk.volumes,
            Share {
                count: 3,
                size: 500,
                unused: 1,
                reclaimable: 100
            }
        );
        assert_eq!(disk.volume_sizes.len(), 2);
        // Shared cache belongs to an image and frees nothing.
        assert_eq!(
            disk.build_cache,
            Share {
                count: 3,
                size: 11,
                unused: 2,
                reclaimable: 7
            }
        );
    }

    fn sample() -> [Value; 3] {
        [
            json!([{"Id": "c1", "SizeRw": 10}, {"Id": "c2", "SizeRw": 20}]),
            json!([
                {"Name": "db", "UsageData": {"Size": 400, "RefCount": 1}},
                {"Name": "old", "UsageData": {"Size": 100, "RefCount": 0}},
                {"Name": "nfs", "UsageData": {"Size": -1, "RefCount": 1}}
            ]),
            json!([
                {"Size": 4, "InUse": true, "Shared": false},
                {"Size": 7, "InUse": false, "Shared": false},
                {"Size": 50, "InUse": false, "Shared": true}
            ]),
        ]
    }

    #[test]
    fn old_and_new_engine_answers_give_the_same_usage() {
        let [containers, volumes, cache] = sample();
        let old = json!({
            "LayersSize": 900, "Containers": containers, "Volumes": volumes, "BuildCache": cache
        });
        check(serde_json::from_value(old.clone()).unwrap());
        // bollard keeps none of the old fields, which is how an old engine is spotted.
        assert!(from_response(serde_json::from_value(old).unwrap()).is_none());

        let [containers, volumes, cache] = sample();
        let new = json!({
            "ImageUsage": {"TotalSize": 900},
            "ContainerUsage": {"Items": containers},
            "VolumeUsage": {"Items": volumes},
            "BuildCacheUsage": {"Items": cache}
        });
        check(from_response(serde_json::from_value(new).unwrap()).unwrap());
    }
}
