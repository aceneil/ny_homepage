use std::{
    path::{Path as FsPath, PathBuf},
    time::Duration,
};

use axum::{
    body::Body,
    extract::{Path, State},
    http::{
        header::{CACHE_CONTROL, CONTENT_TYPE},
        HeaderValue, Method, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use serde_json::json;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{
    collectors::beszel::apply_auth,
    config::{self, RawConfigPayload},
    state::AppState,
};

pub mod snapshot;
pub mod sse;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/snapshot", get(snapshot::get_snapshot))
        .route("/api/stream", get(sse::stream_snapshot))
        .route("/api/icons/{name}", get(get_icon))
        .route("/api/config", get(get_config).post(update_config))
        .route("/api/nodes/{id}/power", post(power_node))
        // 本地开发环境：允许前端（Vite dev server）跨域访问
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
    uptime_sec: u64,
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "homepage-backend",
        version: env!("CARGO_PKG_VERSION"),
        uptime_sec: state.started_at.elapsed().as_secs(),
    })
}

/// 读取 data/ 下的原始配置模板（保留 `${VAR}` 占位符，不返回密钥明文）。
async fn get_config(State(state): State<AppState>) -> Result<Json<RawConfigPayload>, ApiError> {
    let config = state.config.read().await.clone();
    let payload = config
        .read_raw_configs()
        .await
        .map_err(|err| ApiError::internal(format!("读取配置失败: {err:#}")))?;
    Ok(Json(payload))
}

/// 更新 data/docker.json、data/server.json、data/weather.json。
/// 请求体为原始模板（可继续使用 `${VAR}` 占位符）；校验通过后原子写回并热重启 collectors。
async fn update_config(
    State(state): State<AppState>,
    Json(payload): Json<RawConfigPayload>,
) -> Result<Json<RawConfigPayload>, ApiError> {
    let config = state.config.read().await.clone();
    let env = config::load_env_file(&config.env_file)
        .await
        .map_err(|err| ApiError::internal(format!("读取 data/.env 失败: {err:#}")))?;

    // 请求未携带 weather 时沿用磁盘上已有的模板，避免误清空天气位置
    let mut payload = payload;
    if payload.weather.is_none() {
        if let Ok(existing) = config.read_raw_configs().await {
            payload.weather = existing.weather;
        }
    }

    let (docker, nodes, weather_location) =
        config::prepare_configs(&payload, &env, &config.data_dir)
            .map_err(|err| ApiError::bad_request(format!("{err:#}")))?;

    config
        .write_raw_configs(&payload)
        .await
        .map_err(|err| ApiError::internal(format!("写入配置失败: {err:#}")))?;

    state
        .apply_config_data(docker, nodes, weather_location)
        .await;

    Ok(Json(payload))
}

#[derive(Debug, Serialize)]
struct PowerResponse {
    id: String,
    success: bool,
    upstream_status: u16,
}

/// 节点电源控制（可选）：转发到 `monitor.power_control` 配置的上游接口。
async fn power_node(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PowerResponse>, ApiError> {
    let server = {
        let config = state.config.read().await;
        config
            .nodes
            .servers
            .iter()
            .find(|server| server.id == id)
            .cloned()
    }
    .ok_or_else(|| ApiError::not_found(format!("未找到节点 `{id}`")))?;

    let power = server
        .monitor
        .power_control
        .as_ref()
        .filter(|power| power.enabled)
        .ok_or_else(|| ApiError::bad_request(format!("节点 `{id}` 未启用电源控制")))?;

    let endpoint = server
        .endpoint
        .as_ref()
        .ok_or_else(|| ApiError::bad_request(format!("节点 `{id}` 缺少 endpoint")))?;

    let method = Method::from_bytes(
        power
            .method
            .as_deref()
            .unwrap_or("POST")
            .trim()
            .to_uppercase()
            .as_bytes(),
    )
    .map_err(|_| ApiError::bad_request("power_control.method 无效"))?;
    let url = endpoint.url_with_path(power.path.as_deref().unwrap_or("/api/power"));

    let request = state
        .http
        .request(method, url)
        .timeout(Duration::from_millis(server.monitor.timeout_ms.max(500)));
    let request =
        apply_auth(request, server.monitor.auth.as_ref()).map_err(ApiError::bad_request)?;

    let response = request.send().await.map_err(|err| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!("请求节点电源接口失败: {err}"),
        )
    })?;
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!("节点电源接口返回 HTTP {}", status.as_u16()),
        ));
    }

    Ok(Json(PowerResponse {
        id,
        success: true,
        upstream_status: status.as_u16(),
    }))
}

/// `GET /api/icons/{name}`：按 JSON 中 `icon` 字段的键值返回 `data/icon/` 下的图标文件。
/// 例如 `"icon": "enlia"` 会匹配 `data/icon/enlia.png`（也支持 svg / webp / jpg / gif / ico）。
async fn get_icon(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Response, ApiError> {
    let icon_dir = state.config.read().await.data_dir.join("icon");
    let path = resolve_icon_path(&icon_dir, &name)
        .await
        .ok_or_else(|| ApiError::not_found(format!("未找到图标 `{name}`")))?;

    let metadata = tokio::fs::metadata(&path)
        .await
        .map_err(|err| ApiError::internal(format!("读取图标信息失败: {err}")))?;
    if metadata.len() > 5 * 1024 * 1024 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "图标文件超过 5MB 限制",
        ));
    }

    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|err| ApiError::internal(format!("读取图标失败: {err}")))?;
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(icon_content_type(&path)),
    );
    response.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=60"),
    );
    Ok(response)
}

async fn resolve_icon_path(icon_dir: &FsPath, name: &str) -> Option<PathBuf> {
    if name.is_empty()
        || name.len() > 128
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.contains('\0')
    {
        return None;
    }

    let canonical_dir = tokio::fs::canonicalize(icon_dir).await.ok()?;
    if !tokio::fs::metadata(&canonical_dir).await.ok()?.is_dir() {
        return None;
    }

    let mut best: Option<(usize, PathBuf)> = None;
    let mut entries = tokio::fs::read_dir(&canonical_dir).await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        let path = entry.path();
        let Some(extension) = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
        else {
            continue;
        };
        let Some(priority) = icon_priority(&extension) else {
            continue;
        };

        if file_name == name {
            if let Some(safe) = safe_icon_path(&canonical_dir, &path).await {
                return Some(safe);
            }
        }

        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
        if stem.eq_ignore_ascii_case(name) {
            if let Some(safe) = safe_icon_path(&canonical_dir, &path).await {
                if best.as_ref().map(|(p, _)| priority < *p).unwrap_or(true) {
                    best = Some((priority, safe));
                }
            }
        }
    }

    best.map(|(_, path)| path)
}

async fn safe_icon_path(canonical_dir: &FsPath, candidate: &FsPath) -> Option<PathBuf> {
    let resolved = tokio::fs::canonicalize(candidate).await.ok()?;
    if !resolved.starts_with(canonical_dir) {
        return None;
    }
    if !tokio::fs::metadata(&resolved).await.ok()?.is_file() {
        return None;
    }
    Some(resolved)
}

fn icon_priority(extension: &str) -> Option<usize> {
    match extension {
        "png" => Some(0),
        "webp" => Some(1),
        "svg" => Some(2),
        "jpg" | "jpeg" => Some(3),
        "gif" => Some(4),
        "ico" => Some(5),
        _ => None,
    }
}

fn icon_content_type(path: &FsPath) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "error": self.message,
                "status": self.status.as_u16(),
            })),
        )
            .into_response()
    }
}
