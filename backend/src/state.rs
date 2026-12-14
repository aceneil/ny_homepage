use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::Utc;
use tokio::sync::{broadcast, watch, RwLock};
use tracing::warn;

use crate::{
    config::{AppConfig, WeatherLocation},
    models::{
        DashboardEvent, DashboardSnapshot, DockerConfig, LocalHostStatus, ServerFileConfig,
        ServerStatus, ServiceStatus, WeatherSnapshot,
    },
};

/// 全局共享状态：
/// - `snapshot` 保存最新聚合快照；
/// - `events` 用于向 SSE 客户端广播增量事件；
/// - `config` 保存运行时配置，POST `/api/config` 后会热更新；
/// - `reload_tx` 通知 collector supervisor 重启采集任务。
#[derive(Clone)]
pub struct AppState {
    pub snapshot: Arc<RwLock<DashboardSnapshot>>,
    pub events: broadcast::Sender<DashboardEvent>,
    pub config: Arc<RwLock<AppConfig>>,
    pub http: reqwest::Client,
    pub docker_socket: String,
    reload_tx: watch::Sender<u64>,
    pub started_at: Instant,
}

impl AppState {
    pub fn new(config: AppConfig) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            // 不自动跟随重定向，保证 expected_status 中的 301/302 能被准确判断
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("HomepageMonitor/", env!("CARGO_PKG_VERSION")))
            .build()?;

        let docker_socket = config.docker_socket.clone();
        let snapshot = build_initial_snapshot(&config, None);
        let (events, _) = broadcast::channel(512);
        let (reload_tx, _) = watch::channel(0_u64);

        Ok(Self {
            snapshot: Arc::new(RwLock::new(snapshot)),
            events,
            config: Arc::new(RwLock::new(config)),
            http,
            docker_socket,
            reload_tx,
            started_at: Instant::now(),
        })
    }

    pub async fn snapshot(&self) -> DashboardSnapshot {
        self.snapshot.read().await.clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DashboardEvent> {
        self.events.subscribe()
    }

    pub fn reload_receiver(&self) -> watch::Receiver<u64> {
        self.reload_tx.subscribe()
    }

    pub fn request_reload(&self) {
        let next = *self.reload_tx.borrow() + 1;
        let _ = self.reload_tx.send(next);
    }

    pub async fn update_service(&self, status: ServiceStatus) {
        self.upsert_service(status, false).await;
    }

    pub async fn update_bookmark(&self, status: ServiceStatus) {
        self.upsert_service(status, true).await;
    }

    async fn upsert_service(&self, status: ServiceStatus, is_bookmark: bool) {
        let event = {
            let mut snapshot = self.snapshot.write().await;
            let list = if is_bookmark {
                &mut snapshot.bookmarks
            } else {
                &mut snapshot.services
            };
            if let Some(existing) = list.iter_mut().find(|item| item.id == status.id) {
                *existing = status.clone();
            } else {
                list.push(status.clone());
            }
            snapshot.generated_at = Utc::now();
            if is_bookmark {
                DashboardEvent::BookmarkUpdated(status)
            } else {
                DashboardEvent::ServiceUpdated(status)
            }
        };
        let _ = self.events.send(event);
    }

    pub async fn update_server(&self, status: ServerStatus) {
        let event = {
            let mut snapshot = self.snapshot.write().await;
            if let Some(existing) = snapshot
                .servers
                .iter_mut()
                .find(|item| item.id == status.id)
            {
                *existing = status.clone();
            } else {
                snapshot.servers.push(status.clone());
            }
            snapshot.generated_at = Utc::now();
            DashboardEvent::ServerUpdated(status)
        };
        let _ = self.events.send(event);
    }

    /// 采集失败时保留上一次成功的指标，仅标记离线并附带错误信息。
    pub async fn mark_server_error(&self, id: &str, error: String) {
        let event = {
            let mut snapshot = self.snapshot.write().await;
            let status = {
                let Some(server) = snapshot.servers.iter_mut().find(|item| item.id == id) else {
                    warn!(
                        server = id,
                        "mark_server_error: server not found in snapshot"
                    );
                    return;
                };
                server.mark_error(error);
                server.clone()
            };
            snapshot.generated_at = Utc::now();
            DashboardEvent::ServerUpdated(status)
        };
        let _ = self.events.send(event);
    }

    pub async fn update_local_host(&self, status: LocalHostStatus) {
        let event = {
            let mut snapshot = self.snapshot.write().await;
            snapshot.local_host = Some(status.clone());
            snapshot.generated_at = Utc::now();
            DashboardEvent::LocalHostUpdated(status)
        };
        let _ = self.events.send(event);
    }

    pub async fn update_weather(&self, weather: WeatherSnapshot) {
        let event = {
            let mut snapshot = self.snapshot.write().await;
            snapshot.weather = Some(weather.clone());
            snapshot.generated_at = Utc::now();
            DashboardEvent::WeatherUpdated(weather)
        };
        let _ = self.events.send(event);
    }

    /// 应用通过 POST `/api/config` 更新的 docker / server 配置：
    /// 1. 保留 id 相同的已有状态，重建快照；
    /// 2. 广播完整快照；
    /// 3. 通知 supervisor 重启 collectors。
    pub async fn apply_config_data(
        &self,
        docker: DockerConfig,
        nodes: ServerFileConfig,
        weather_location: Option<WeatherLocation>,
    ) {
        let old_snapshot = self.snapshot().await;
        let new_config = {
            let mut config = self.config.write().await;
            config.docker = docker;
            config.nodes = nodes;
            config.weather_location = weather_location;
            config.clone()
        };
        let new_snapshot = build_initial_snapshot(&new_config, Some(&old_snapshot));
        {
            let mut guard = self.snapshot.write().await;
            *guard = new_snapshot.clone();
        }
        let _ = self
            .events
            .send(DashboardEvent::ConfigReloaded(new_snapshot));
        self.request_reload();
    }
}

fn build_initial_snapshot(
    config: &AppConfig,
    previous: Option<&DashboardSnapshot>,
) -> DashboardSnapshot {
    let services = config
        .docker
        .services
        .iter()
        .map(|target| {
            previous
                .and_then(|old| old.services.iter().find(|s| s.id == target.id).cloned())
                .unwrap_or_else(|| ServiceStatus::pending(target))
        })
        .collect();

    let bookmarks = config
        .docker
        .bookmarks
        .iter()
        .map(|target| {
            previous
                .and_then(|old| old.bookmarks.iter().find(|s| s.id == target.id).cloned())
                .unwrap_or_else(|| ServiceStatus::pending(target))
        })
        .collect();

    let servers = config
        .nodes
        .servers
        .iter()
        .map(|server| {
            previous
                .and_then(|old| old.servers.iter().find(|s| s.id == server.id).cloned())
                .unwrap_or_else(|| ServerStatus::pending(server))
        })
        .collect();

    let local_host = config.nodes.local_host.as_ref().map(|cfg| {
        previous
            .and_then(|old| old.local_host.clone())
            .unwrap_or_else(|| LocalHostStatus::pending(cfg))
    });

    // 不做占位数据：只有启用天气且已配置位置时，才保留上一次成功拉取的天气
    let weather = if config.weather.enabled && config.weather_location.is_some() {
        previous.and_then(|old| old.weather.clone())
    } else {
        None
    };

    DashboardSnapshot {
        generated_at: Utc::now(),
        services,
        bookmarks,
        servers,
        local_host,
        weather,
    }
}
