use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tracing::warn;

use crate::models::{DockerConfig, ProbeTargetConfig, ServerFileConfig};

// ============================================================================
// config/config.toml：只保存非敏感的运行参数
// 密钥、Token、端点 IP、用户名、SSH 私钥、天气位置等全部位于 data/
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct ConfigFile {
    #[serde(default)]
    pub server: ServerSettings,
    #[serde(default)]
    pub paths: PathsSettings,
    #[serde(default)]
    pub host: HostSettings,
    #[serde(default)]
    pub weather: WeatherSettings,
    #[serde(default)]
    pub sse: SseSettings,
    #[serde(default)]
    pub probe: ProbeSettings,
    #[serde(default)]
    pub docker: DockerSettings,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerSettings {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
        }
    }
}

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    1103
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathsSettings {
    /// 所有私有配置、密钥、环境变量所在目录
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
}

impl Default for PathsSettings {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
        }
    }
}

fn default_data_dir() -> String {
    "../data".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct HostSettings {
    #[serde(default = "default_host_interval")]
    pub interval_sec: u64,
}

impl Default for HostSettings {
    fn default() -> Self {
        Self {
            interval_sec: default_host_interval(),
        }
    }
}

fn default_host_interval() -> u64 {
    2
}

/// config.toml 中的天气开关；位置等隐私信息来自 data/weather.json。
/// 天气每天本地时间 0 点后抓取一次，失败后每 15 分钟重试，连续 23 小时失败则停止等待维护。
#[derive(Debug, Clone, Deserialize)]
pub struct WeatherSettings {
    #[serde(default = "default_weather_enabled")]
    pub enabled: bool,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            enabled: default_weather_enabled(),
        }
    }
}

fn default_weather_enabled() -> bool {
    true
}

/// data/weather.json：包含城市、经纬度等隐私信息，支持 ${VAR} 占位符。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherLocation {
    pub city: String,
    #[serde(deserialize_with = "deserialize_f64")]
    pub latitude: f64,
    #[serde(deserialize_with = "deserialize_f64")]
    pub longitude: f64,
    pub timezone: String,
}

fn deserialize_f64<'de, D>(deserializer: D) -> std::result::Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumberOrString {
        Number(f64),
        String(String),
    }

    match NumberOrString::deserialize(deserializer)? {
        NumberOrString::Number(value) => Ok(value),
        NumberOrString::String(text) => {
            text.trim().parse::<f64>().map_err(serde::de::Error::custom)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SseSettings {
    #[serde(default = "default_heartbeat")]
    pub heartbeat_sec: u64,
}

impl Default for SseSettings {
    fn default() -> Self {
        Self {
            heartbeat_sec: default_heartbeat(),
        }
    }
}

fn default_heartbeat() -> u64 {
    15
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProbeSettings {
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: usize,
}

impl Default for ProbeSettings {
    fn default() -> Self {
        Self {
            max_concurrency: default_max_concurrency(),
        }
    }
}

fn default_max_concurrency() -> usize {
    32
}


/// Docker Engine API 连接配置（用于采集容器 CPU / 内存占用）。
#[derive(Debug, Clone, Deserialize)]
pub struct DockerSettings {
    #[serde(default = "default_docker_socket")]
    pub socket: String,
}

impl Default for DockerSettings {
    fn default() -> Self {
        Self {
            socket: default_docker_socket(),
        }
    }
}

fn default_docker_socket() -> String {
    "/var/run/docker.sock".to_string()
}

// ============================================================================
// 运行时配置：config.toml + data/ 下的私有数据
// ============================================================================

pub type EnvMap = HashMap<String, String>;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerSettings,
    pub host: HostSettings,
    pub weather: WeatherSettings,
    pub weather_location: Option<WeatherLocation>,
    pub sse: SseSettings,
    pub probe: ProbeSettings,
    pub docker_socket: String,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
    pub env_file: PathBuf,
    pub docker_file: PathBuf,
    pub server_file: PathBuf,
    pub weather_file: PathBuf,
    pub keys_dir: PathBuf,
    /// 已展开 ${VAR} 的运行时配置
    pub docker: DockerConfig,
    pub nodes: ServerFileConfig,
}

/// GET/POST `/api/config` 的请求与响应体。
/// 使用未经展开的原始 JSON 模板（保留 `${VAR}` 占位符），避免接口泄漏密钥明文。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawConfigPayload {
    pub docker: Value,
    pub server: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<Value>,
}

impl AppConfig {
    pub async fn load(path: impl AsRef<Path>) -> Result<Self> {
        let config_path = path.as_ref().to_path_buf();
        let raw = tokio::fs::read_to_string(&config_path)
            .await
            .with_context(|| format!("读取配置文件失败: {}", config_path.display()))?;
        let file: ConfigFile = toml::from_str(&raw)
            .with_context(|| format!("解析配置文件失败: {}", config_path.display()))?;

        // 容器/部署环境可通过 HOMEPAGE_DATA_DIR 覆盖 data 目录（例如 Docker 中设为 /data）
        let data_dir_setting = std::env::var("HOMEPAGE_DATA_DIR")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| file.paths.data_dir.clone());
        let data_dir = resolve_data_path(&data_dir_setting, &config_path);
        let env_file = data_dir.join(".env");
        let docker_file = data_dir.join("docker.json");
        let server_file = data_dir.join("server.json");
        let weather_file = data_dir.join("weather.json");
        let keys_dir = data_dir.join("keys");

        let env = load_env_file(&env_file).await?;
        if !env_file.exists() {
            warn!(
                env_file = %env_file.display(),
                "data/.env 不存在，将只使用系统环境变量展开 ${{VAR}} 占位符"
            );
        }

        let docker: DockerConfig = read_json_expanded(&docker_file, &env).await?;
        let mut nodes: ServerFileConfig = read_json_expanded(&server_file, &env).await?;
        resolve_private_key_paths(&mut nodes, &data_dir);

        let weather_location = if weather_file.exists() {
            let location: WeatherLocation = read_json_expanded(&weather_file, &env).await?;
            validate_weather_location(&location).map_err(|msg| anyhow!(msg))?;
            Some(location)
        } else {
            None
        };
        if file.weather.enabled && weather_location.is_none() {
            warn!(
                weather_file = %weather_file.display(),
                "未找到 data/weather.json，天气采集将保持关闭，天气面板显示为空"
            );
        }

        validate_configs(&docker, &nodes).map_err(|msg| anyhow!(msg))?;

        let docker_socket = std::env::var("DOCKER_SOCKET")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(file.docker.socket);

        Ok(Self {
            server: file.server,
            host: file.host,
            weather: file.weather,
            weather_location,
            sse: file.sse,
            probe: file.probe,
            docker_socket,
            config_path,
            data_dir,
            env_file,
            docker_file,
            server_file,
            weather_file,
            keys_dir,
            docker,
            nodes,
        })
    }

    /// 读取 data/ 下的原始模板文件（用于 GET `/api/config`），保留 `${VAR}` 占位符。
    pub async fn read_raw_configs(&self) -> Result<RawConfigPayload> {
        let docker = read_json_value(&self.docker_file).await?;
        let server = read_json_value(&self.server_file).await?;
        let weather = if self.weather_file.exists() {
            Some(read_json_value(&self.weather_file).await?)
        } else {
            None
        };
        Ok(RawConfigPayload {
            docker,
            server,
            weather,
        })
    }

    /// 将 POST `/api/config` 的原始模板写回 data/ 下对应文件（保留占位符）。
    pub async fn write_raw_configs(&self, payload: &RawConfigPayload) -> Result<()> {
        write_json_atomic(&self.docker_file, &payload.docker).await?;
        write_json_atomic(&self.server_file, &payload.server).await?;
        if let Some(weather) = &payload.weather {
            write_json_atomic(&self.weather_file, weather).await?;
        }
        Ok(())
    }
}

/// 将原始模板（可能存在 `${VAR}`）结合 `.env` 与系统环境变量展开，并完成校验。
pub fn prepare_configs(
    payload: &RawConfigPayload,
    env: &EnvMap,
    data_dir: &Path,
) -> Result<(DockerConfig, ServerFileConfig, Option<WeatherLocation>)> {
    let docker_source = data_dir.join("docker.json");
    let server_source = data_dir.join("server.json");
    let weather_source = data_dir.join("weather.json");

    let docker_value = expand_json_value(payload.docker.clone(), env, &docker_source)?;
    let server_expanded = expand_json_value(payload.server.clone(), env, &server_source)?;

    let docker: DockerConfig = serde_json::from_value(docker_value)
        .with_context(|| format!("解析 {} 失败", docker_source.display()))?;
    let mut nodes: ServerFileConfig = serde_json::from_value(server_expanded)
        .with_context(|| format!("解析 {} 失败", server_source.display()))?;
    resolve_private_key_paths(&mut nodes, data_dir);

    let weather_location = match &payload.weather {
        Some(weather) => {
            let expanded = expand_json_value(weather.clone(), env, &weather_source)?;
            let location: WeatherLocation = serde_json::from_value(expanded)
                .with_context(|| format!("解析 {} 失败", weather_source.display()))?;
            validate_weather_location(&location).map_err(|msg| anyhow!(msg))?;
            Some(location)
        }
        None => None,
    };

    validate_configs(&docker, &nodes).map_err(|msg| anyhow!(msg))?;
    Ok((docker, nodes, weather_location))
}

// ============================================================================
// 环境变量与 ${VAR} 展开
// ============================================================================

pub async fn load_env_file(path: &Path) -> Result<EnvMap> {
    if !path.exists() {
        return Ok(HashMap::new());
    }
    let raw = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("读取环境变量文件失败: {}", path.display()))?;
    parse_env_file(&raw).with_context(|| format!("解析环境变量文件失败: {}", path.display()))
}

fn parse_env_file(raw: &str) -> Result<EnvMap> {
    let mut vars = HashMap::new();
    for (index, raw_line) in raw.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").map(str::trim).unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            bail!("第 {} 行缺少 `=`", index + 1);
        };
        let key = key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            bail!("第 {} 行的变量名 `{}` 无效", index + 1, key);
        }
        vars.insert(key.to_string(), parse_env_value(value.trim()));
    }
    Ok(vars)
}

fn parse_env_value(value: &str) -> String {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        if (bytes[0] == b'"' && bytes[value.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[value.len() - 1] == b'\'')
        {
            return value[1..value.len() - 1].to_string();
        }
    }
    match value.find(" #") {
        Some(index) => value[..index].trim_end().to_string(),
        None => value.to_string(),
    }
}

/// 展开字符串中的全部 `${NAME}` 占位符；系统环境变量优先于 `.env`。
fn expand_env_string(input: &str, env: &EnvMap, source: &Path) -> Result<String> {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("${") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            bail!(
                "{}: 存在未闭合的 ${{...}} 占位符: {input}",
                source.display()
            );
        };
        let name = &after[..end];
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            bail!("{}: 无效的环境变量占位符 `${{{name}}}`", source.display());
        }
        let value = std::env::var(name)
            .ok()
            .or_else(|| env.get(name).cloned())
            .ok_or_else(|| {
                anyhow!(
                    "{}: 缺少环境变量 ${{{name}}}，请在 data/.env 中配置（参考 data/.env.example）",
                    source.display()
                )
            })?;
        output.push_str(&value);
        rest = &after[end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

fn expand_json_value(value: Value, env: &EnvMap, source: &Path) -> Result<Value> {
    match value {
        Value::String(text) => Ok(Value::String(expand_env_string(&text, env, source)?)),
        Value::Array(items) => items
            .into_iter()
            .map(|item| expand_json_value(item, env, source))
            .collect::<Result<Vec<_>>>()
            .map(Value::Array),
        Value::Object(map) => {
            let mut expanded = Map::with_capacity(map.len());
            for (key, item) in map {
                let key = expand_env_string(&key, env, source)?;
                let item = expand_json_value(item, env, source)?;
                expanded.insert(key, item);
            }
            Ok(Value::Object(expanded))
        }
        other => Ok(other),
    }
}

/// 私钥相对路径以 data/ 为基准解析，保证密钥文件统一从 data/keys/ 读取。
fn resolve_private_key_paths(nodes: &mut ServerFileConfig, data_dir: &Path) {
    for server in &mut nodes.servers {
        if let Some(auth) = &mut server.monitor.auth {
            if let Some(path) = &mut auth.private_key_path {
                let trimmed = path.trim();
                let candidate = PathBuf::from(trimmed);
                if !trimmed.is_empty() && !candidate.is_absolute() {
                    *path = data_dir.join(candidate).to_string_lossy().into_owned();
                }
            }
        }
    }
}

// ============================================================================
// JSON 读取与路径解析
// ============================================================================

async fn read_json_value(path: &Path) -> Result<Value> {
    let raw = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("读取数据文件失败: {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("解析数据文件失败: {}", path.display()))
}

async fn read_json_expanded<T>(path: &Path, env: &EnvMap) -> Result<T>
where
    T: for<'de> Deserialize<'de>,
{
    let value = read_json_value(path).await?;
    let expanded = expand_json_value(value, env, path)?;
    serde_json::from_value(expanded)
        .with_context(|| format!("解析数据文件失败: {}", path.display()))
}

/// 相对路径优先按当前工作目录解析，其次按 `backend/` 目录（config 文件的上上级）解析，
/// 最后按 config 文件所在目录解析。
fn resolve_data_path(configured: &str, config_path: &Path) -> PathBuf {
    let p = PathBuf::from(configured);
    if p.is_absolute() {
        return p;
    }

    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(&p);
        if candidate.exists() {
            return candidate;
        }
    }

    if let Some(backend_dir) = config_path.parent().and_then(Path::parent) {
        let candidate = backend_dir.join(&p);
        if candidate.exists() {
            return candidate;
        }
    }

    if let Some(config_dir) = config_path.parent() {
        let candidate = config_dir.join(&p);
        if candidate.exists() {
            return candidate;
        }
    }

    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(p)
}

async fn write_json_atomic<T>(path: &Path, value: &T) -> Result<()>
where
    T: Serialize,
{
    let content = serde_json::to_string_pretty(value)? + "\n";
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("创建目录失败: {}", parent.display()))?;
    }
    let tmp_path = path.with_extension("json.tmp");
    tokio::fs::write(&tmp_path, content)
        .await
        .with_context(|| format!("写入临时文件失败: {}", tmp_path.display()))?;
    tokio::fs::rename(&tmp_path, path)
        .await
        .with_context(|| format!("替换配置文件失败: {}", path.display()))?;
    Ok(())
}

// ============================================================================
// 校验
// ============================================================================

fn validate_weather_location(location: &WeatherLocation) -> std::result::Result<(), String> {
    if location.city.trim().is_empty() {
        return Err("weather.json: city 不能为空".to_string());
    }
    if !(-90.0..=90.0).contains(&location.latitude) {
        return Err("weather.json: latitude 必须在 -90 到 90 之间".to_string());
    }
    if !(-180.0..=180.0).contains(&location.longitude) {
        return Err("weather.json: longitude 必须在 -180 到 180 之间".to_string());
    }
    if location.timezone.trim().is_empty() {
        return Err("weather.json: timezone 不能为空".to_string());
    }
    Ok(())
}

pub fn validate_configs(
    docker: &DockerConfig,
    nodes: &ServerFileConfig,
) -> std::result::Result<(), String> {
    let mut seen_ids: HashSet<String> = HashSet::new();

    for target in &docker.services {
        validate_probe_target(target, "service", &mut seen_ids)?;
    }
    for target in &docker.bookmarks {
        validate_probe_target(target, "bookmark", &mut seen_ids)?;
    }

    for server in &nodes.servers {
        ensure_unique_id(&server.id, "server", &mut seen_ids)?;
        if server.name.trim().is_empty() {
            return Err(format!("server `{}`: name 不能为空", server.id));
        }
        if server.monitor.interval_sec == 0 {
            return Err(format!("server `{}`: interval_sec 必须大于 0", server.id));
        }
        if server.monitor.timeout_ms == 0 {
            return Err(format!("server `{}`: timeout_ms 必须大于 0", server.id));
        }
        match server.monitor.kind.as_str() {
            "beszel_agent" | "prometheus_node_exporter" | "ssh" | "local_sysinfo" => {}
            other => {
                return Err(format!(
                    "server `{}`: 不支持的 monitor.type `{other}`",
                    server.id
                ))
            }
        }
        if server.monitor.kind != "local_sysinfo" {
            let endpoint = server
                .endpoint
                .as_ref()
                .ok_or_else(|| format!("server `{}`: 缺少 endpoint", server.id))?;
            if endpoint.ip.trim().is_empty() || endpoint.port == 0 {
                return Err(format!(
                    "server `{}`: endpoint.ip / endpoint.port 无效",
                    server.id
                ));
            }
        }
        if let Some(power) = &server.monitor.power_control {
            if power.enabled && server.endpoint.is_none() {
                return Err(format!(
                    "server `{}`: 启用 power_control 需要 endpoint",
                    server.id
                ));
            }
        }
        if server.monitor.kind == "ssh" {
            let auth = server
                .monitor
                .auth
                .as_ref()
                .ok_or_else(|| format!("server `{}`: ssh 监控缺少 auth 配置", server.id))?;
            if auth
                .private_key_path
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                return Err(format!(
                    "server `{}`: ssh auth.private_key_path 不能为空",
                    server.id
                ));
            }
        }
    }

    if let Some(local) = &nodes.local_host {
        ensure_unique_id(&local.id, "local_host", &mut seen_ids)?;
        if local.name.trim().is_empty() {
            return Err("local_host: name 不能为空".to_string());
        }
        if local.monitor.interval_sec == 0 {
            return Err("local_host: interval_sec 必须大于 0".to_string());
        }
        if local.monitor.kind != "local_sysinfo" {
            return Err(format!(
                "local_host: 不支持的 monitor.type `{}`（仅支持 local_sysinfo）",
                local.monitor.kind
            ));
        }
    }

    Ok(())
}

fn ensure_unique_id(
    id: &str,
    kind: &str,
    seen: &mut HashSet<String>,
) -> std::result::Result<(), String> {
    if id.trim().is_empty() {
        return Err(format!("{kind}: id 不能为空"));
    }
    if !seen.insert(id.to_string()) {
        return Err(format!("id 重复: `{id}`"));
    }
    Ok(())
}

fn validate_probe_target(
    target: &ProbeTargetConfig,
    kind: &str,
    seen: &mut HashSet<String>,
) -> std::result::Result<(), String> {
    ensure_unique_id(&target.id, kind, seen).map_err(|e| format!("{kind} `{}`: {e}", target.id))?;
    if target.name.trim().is_empty() {
        return Err(format!("{kind} `{}`: name 不能为空", target.id));
    }
    if target.endpoint.ip.trim().is_empty() || target.endpoint.port == 0 {
        return Err(format!(
            "{kind} `{}`: endpoint.ip / endpoint.port 无效",
            target.id
        ));
    }
    if target.monitor.interval_sec == 0 {
        return Err(format!("{kind} `{}`: interval_sec 必须大于 0", target.id));
    }
    if target.monitor.timeout_ms == 0 {
        return Err(format!("{kind} `{}`: timeout_ms 必须大于 0", target.id));
    }
    match target.monitor.kind.as_str() {
        "http" | "tcp" => {}
        other => {
            return Err(format!(
                "{kind} `{}`: 不支持的 monitor.type `{other}`",
                target.id
            ))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_env_file_with_comments_and_quotes() {
        let env = parse_env_file(
            r#"
# comment
PLAIN=value
CITY=Example City
QUOTED="a value # not comment"
SINGLE='single value'
export EXPORTED=ok
INLINE=value # trailing comment
"#,
        )
        .unwrap();
        assert_eq!(env["PLAIN"], "value");
        assert_eq!(env["CITY"], "Example City");
        assert_eq!(env["QUOTED"], "a value # not comment");
        assert_eq!(env["SINGLE"], "single value");
        assert_eq!(env["EXPORTED"], "ok");
        assert_eq!(env["INLINE"], "value");
    }

    #[test]
    fn expands_env_in_strings_and_json() {
        let env = HashMap::from([
            ("TEST_HOST_X".to_string(), "192.0.2.10".to_string()),
            ("TEST_PORT_X".to_string(), "8080".to_string()),
        ]);
        let source = Path::new("docker.json");
        let value = json!({
            "url": "http://${TEST_HOST_X}:${TEST_PORT_X}/health",
            "nested": ["${TEST_HOST_X}"],
            "plain": 42
        });
        let expanded = expand_json_value(value, &env, source).unwrap();
        assert_eq!(expanded["url"], "http://192.0.2.10:8080/health");
        assert_eq!(expanded["nested"][0], "192.0.2.10");
        assert_eq!(expanded["plain"], 42);
    }

    #[test]
    fn missing_env_variable_is_an_error() {
        let env = HashMap::new();
        let error = expand_env_string(
            "${UNIQUE_MISSING_TEST_VAR_12345}",
            &env,
            Path::new("x.json"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("UNIQUE_MISSING_TEST_VAR_12345"));
    }

    #[test]
    fn weather_location_accepts_numeric_strings() {
        let location: WeatherLocation = serde_json::from_value(json!({
            "city": "Test City",
            "latitude": "30.2741",
            "longitude": "120.1551",
            "timezone": "Asia/Shanghai"
        }))
        .unwrap();
        assert!((location.latitude - 30.2741).abs() < 1e-9);
        assert!((location.longitude - 120.1551).abs() < 1e-9);
    }

    #[test]
    fn relative_private_key_is_resolved_under_data_dir() {
        let mut nodes: ServerFileConfig = serde_json::from_value(json!({
            "servers": [{
                "id": "s1",
                "name": "s1",
                "endpoint": {"ip": "127.0.0.1", "port": 22, "scheme": "ssh"},
                "monitor": {
                    "type": "ssh",
                    "auth": {"type": "key", "username": "u", "private_key_path": "keys/id_ed25519"}
                }
            }]
        }))
        .unwrap();
        resolve_private_key_paths(&mut nodes, Path::new("/srv/homepage/data"));
        assert_eq!(
            nodes.servers[0]
                .monitor
                .auth
                .as_ref()
                .unwrap()
                .private_key_path
                .as_deref(),
            Some("/srv/homepage/data/keys/id_ed25519")
        );
    }
}
