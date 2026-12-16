use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================================
// 配置文件模型（data/docker.json、data/server.json）
// ============================================================================

fn default_scheme() -> String {
    "http".to_string()
}

fn default_probe_method() -> String {
    "GET".to_string()
}

fn default_probe_timeout_ms() -> u64 {
    2_000
}

fn default_probe_interval_sec() -> u64 {
    10
}

fn default_server_interval_sec() -> u64 {
    5
}

fn default_local_interval_sec() -> u64 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointConfig {
    pub ip: String,
    pub port: u16,
    #[serde(default = "default_scheme")]
    pub scheme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl EndpointConfig {
    /// host:port，IPv6 地址会自动补上方括号。
    pub fn host_port(&self) -> String {
        let host = self.ip.trim();
        if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]:{}", self.port)
        } else {
            format!("{host}:{}", self.port)
        }
    }

    pub fn base_url(&self) -> String {
        format!("{}://{}", self.scheme, self.host_port())
    }

    /// 监控端点的完整 URL，路径为空时使用 `/`。
    pub fn url(&self) -> String {
        self.url_with_path(self.path.as_deref().unwrap_or("/"))
    }

    pub fn url_with_path(&self, path: &str) -> String {
        let path = path.trim();
        if path.is_empty() {
            format!("{}/", self.base_url())
        } else {
            format!("{}/{}", self.base_url(), path.trim_start_matches('/'))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeMonitorConfig {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "default_probe_method")]
    pub method: String,
    #[serde(default = "default_probe_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_probe_interval_sec")]
    pub interval_sec: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected_status: Vec<u16>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub treat_403_as_ok: bool,
    /// 可选：对应的 Docker 容器名；配置后采集该容器的 CPU / 内存占用
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// docker.json 中 services 与 bookmarks 共用的条目结构。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeTargetConfig {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// 可选：点击卡片时打开的项目地址；未配置时使用 `endpoint` 的 `scheme://ip:port`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub endpoint: EndpointConfig,
    pub monitor: ProbeMonitorConfig,
}

impl ProbeTargetConfig {
    pub fn project_url(&self) -> String {
        self.url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.endpoint.base_url())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DockerConfig {
    #[serde(default)]
    pub services: Vec<ProbeTargetConfig>,
    #[serde(default)]
    pub bookmarks: Vec<ProbeTargetConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_key_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerControlConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerMonitorConfig {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "default_server_interval_sec")]
    pub interval_sec: u64,
    #[serde(default = "default_probe_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthConfig>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub field_mapping: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_control: Option<PowerControlConfig>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub commands: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<EndpointConfig>,
    pub monitor: ServerMonitorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalHostMonitorConfig {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "default_local_interval_sec")]
    pub interval_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalHostConfig {
    pub id: String,
    pub name: String,
    pub monitor: LocalHostMonitorConfig,
}

/// server.json 的顶层结构。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerFileConfig {
    #[serde(default)]
    pub servers: Vec<ServerConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_host: Option<LocalHostConfig>,
}

// ============================================================================
// 运行时快照模型
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// 可选：关联的 Docker 容器名
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// 监控端点的 ip:port（用于卡片展示）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// 点击卡片在新页面打开的项目地址
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub ok: bool,
    /// 状态文案：如 `200 OK`、`403 Forbidden`、`ERROR`、`PENDING`
    pub status: String,
    pub latency_ms: u64,
    /// 容器 CPU 占用百分比（配置 monitor.container 时由 Docker API 采集）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_percent: Option<f64>,
    /// 容器已用内存（字节）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem_used_bytes: Option<u64>,
    /// 容器内存限额（字节）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem_limit_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<DateTime<Utc>>,
}

impl ServiceStatus {
    pub fn pending(target: &ProbeTargetConfig) -> Self {
        Self {
            id: target.id.clone(),
            name: target.name.clone(),
            category: target.category.clone(),
            icon: target.icon.clone(),
            color: target.color.clone(),
            container: target.monitor.container.clone(),
            endpoint: Some(target.endpoint.host_port()),
            url: Some(target.project_url()),
            ok: false,
            status: "PENDING".to_string(),
            latency_ms: 0,
            cpu_percent: None,
            mem_used_bytes: None,
            mem_limit_bytes: None,
            error: None,
            checked_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub id: String,
    pub name: String,
    /// 可选：服务器监控端点的 ip:port（用于卡片展示）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    pub online: bool,
    /// 状态文案：`ONLINE` / `ERROR` / `PENDING`
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_days: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<DateTime<Utc>>,
}

impl ServerStatus {
    pub fn pending(server: &ServerConfig) -> Self {
        Self {
            id: server.id.clone(),
            name: server.name.clone(),
            endpoint: server.endpoint.as_ref().map(|endpoint| endpoint.host_port()),
            online: false,
            status: "PENDING".to_string(),
            os: None,
            uptime_days: None,
            cpu_percent: None,
            mem_percent: None,
            disk_percent: None,
            temperature_c: None,
            error: None,
            checked_at: None,
        }
    }

    /// 上游采集失败时保留最近一次成功的指标，只更新在线状态与错误信息。
    pub fn mark_error(&mut self, error: String) {
        self.online = false;
        self.status = "ERROR".to_string();
        self.error = Some(error);
        self.checked_at = Some(Utc::now());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskStatus {
    /// 设备名（如 `/dev/nvme0n1p2`）或容器根文件系统名（如 `overlay`）
    pub name: String,
    /// 挂载点（如 `/`、`/boot/efi`）
    pub mount_point: String,
    pub total_bytes: u64,
    /// 可用空间（字节）
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalHostStatus {
    pub id: String,
    pub name: String,
    pub online: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel_version: Option<String>,
    pub uptime_sec: u64,
    pub cpu_percent: f64,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub mem_percent: f64,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_percent: f64,
    /// 当前宿主机可见的全部磁盘（已过滤伪文件系统并去重）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disks: Vec<DiskStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_temperature_c: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fan_rpm: Option<u32>,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_avg: Option<[f64; 3]>,
    pub checked_at: DateTime<Utc>,
}

impl LocalHostStatus {
    pub fn pending(cfg: &LocalHostConfig) -> Self {
        Self {
            id: cfg.id.clone(),
            name: cfg.name.clone(),
            online: false,
            os: None,
            hostname: None,
            kernel_version: None,
            uptime_sec: 0,
            cpu_percent: 0.0,
            mem_used_bytes: 0,
            mem_total_bytes: 0,
            mem_percent: 0.0,
            disk_used_bytes: 0,
            disk_total_bytes: 0,
            disk_percent: 0.0,
            disks: Vec::new(),
            cpu_temperature_c: None,
            fan_rpm: None,
            swap_used_bytes: 0,
            swap_total_bytes: 0,
            net_rx_bps: 0.0,
            net_tx_bps: 0.0,
            load_avg: None,
            checked_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub city: String,
    pub condition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<f64>,
    pub feels_like_c: f64,
    pub peak_c: f64,
    /// 13 个用于前端柱状图的相对高度（14–46；今天 0–22 点每 2 小时一根，第 13 根为明天 0 点）
    pub bars: Vec<f64>,
    /// 每根柱子对应的本地时间（HH:MM；第 13 根为 24:00）
    pub bar_times: Vec<String>,
    /// 每根柱子对应的实际温度
    pub bar_temperatures: Vec<f64>,
    /// 最高温度所在的柱子下标
    pub highlight_index: usize,
    /// 当前时间所在 2 小时时段对应的柱子下标（初始值，前端计时器会按时间刷新）
    pub current_index: usize,
    /// 位置所在时区与 UTC 的偏移秒数（前端据此用计时器计算当前柱子）
    #[serde(default)]
    pub utc_offset_seconds: i64,
    pub updated_at: DateTime<Utc>,
    /// 数据来源，例如 `open-meteo`
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub generated_at: DateTime<Utc>,
    pub services: Vec<ServiceStatus>,
    pub bookmarks: Vec<ServiceStatus>,
    pub servers: Vec<ServerStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_host: Option<LocalHostStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherSnapshot>,
}

/// SSE 推送事件：type 为事件名称，data 为对应数据。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum DashboardEvent {
    Snapshot(DashboardSnapshot),
    ServiceUpdated(ServiceStatus),
    BookmarkUpdated(ServiceStatus),
    ServerUpdated(ServerStatus),
    LocalHostUpdated(LocalHostStatus),
    WeatherUpdated(WeatherSnapshot),
    ConfigReloaded(DashboardSnapshot),
}

impl DashboardEvent {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Snapshot(_) => "snapshot",
            Self::ServiceUpdated(_) => "service_updated",
            Self::BookmarkUpdated(_) => "bookmark_updated",
            Self::ServerUpdated(_) => "server_updated",
            Self::LocalHostUpdated(_) => "local_host_updated",
            Self::WeatherUpdated(_) => "weather_updated",
            Self::ConfigReloaded(_) => "config_reloaded",
        }
    }
}
