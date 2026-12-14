use std::{collections::HashMap, path::Path, process::Stdio, time::Duration};

use chrono::Utc;
use reqwest::RequestBuilder;
use serde_json::Value;
use tokio::time::timeout;
use tracing::{info, warn};

use crate::{
    models::{AuthConfig, EndpointConfig, ServerConfig, ServerStatus},
    state::AppState,
};

#[derive(Debug, Default, Clone)]
struct ServerMetrics {
    os: Option<String>,
    uptime_days: Option<f64>,
    cpu_percent: Option<f64>,
    mem_percent: Option<f64>,
    disk_percent: Option<f64>,
    temperature_c: Option<f64>,
}

/// 远程服务器采集任务：支持 Beszel Agent、node_exporter 与 SSH。
pub async fn run(state: AppState, server: ServerConfig) {
    let interval = Duration::from_secs(server.monitor.interval_sec.max(1));
    let mut prev_cpu: Option<CpuSample> = None;
    let mut last_error: Option<String> = None;

    loop {
        match collect_once(&state.http, &server, &mut prev_cpu).await {
            Ok(metrics) => {
                if last_error.take().is_some() {
                    info!(server = %server.id, "server collector recovered");
                }
                let status = ServerStatus {
                    id: server.id.clone(),
                    name: server.name.clone(),
                    endpoint: server.endpoint.as_ref().map(|endpoint| endpoint.host_port()),
                    online: true,
                    status: "ONLINE".to_string(),
                    os: metrics.os,
                    uptime_days: metrics.uptime_days.map(round2),
                    cpu_percent: metrics.cpu_percent.map(clamp_percent),
                    mem_percent: metrics.mem_percent.map(clamp_percent),
                    disk_percent: metrics.disk_percent.map(clamp_percent),
                    temperature_c: metrics.temperature_c.map(round2),
                    error: None,
                    checked_at: Some(Utc::now()),
                };
                state.update_server(status).await;
            }
            Err(err) => {
                if last_error.as_deref() != Some(err.as_str()) {
                    warn!(server = %server.id, error = %err, "server metrics fetch failed");
                }
                last_error = Some(err.clone());
                state.mark_server_error(&server.id, err).await;
            }
        }
        tokio::time::sleep(interval).await;
    }
}

async fn collect_once(
    client: &reqwest::Client,
    server: &ServerConfig,
    prev_cpu: &mut Option<CpuSample>,
) -> Result<ServerMetrics, String> {
    match server.monitor.kind.as_str() {
        "beszel_agent" => collect_beszel(client, server).await,
        "prometheus_node_exporter" => collect_prometheus(client, server, prev_cpu).await,
        "ssh" => collect_ssh(server).await,
        "local_sysinfo" => {
            Err("local_sysinfo 应配置在 local_host，而不是 servers 列表".to_string())
        }
        other => Err(format!("unsupported server monitor type: {other}")),
    }
}

fn require_endpoint(server: &ServerConfig) -> Result<&EndpointConfig, String> {
    server
        .endpoint
        .as_ref()
        .ok_or_else(|| format!("server `{}` 缺少 endpoint", server.id))
}

pub(crate) fn apply_auth(
    mut request: RequestBuilder,
    auth: Option<&AuthConfig>,
) -> Result<RequestBuilder, String> {
    let Some(auth) = auth else {
        return Ok(request);
    };
    match auth.kind.to_ascii_lowercase().as_str() {
        "bearer" => {
            let token = auth
                .token
                .as_deref()
                .filter(|token| !token.is_empty())
                .ok_or_else(|| "auth.token 不能为空".to_string())?;
            request = request.bearer_auth(token);
        }
        "basic" => {
            let username = auth.username.as_deref().unwrap_or("");
            let password = auth.token.as_deref().unwrap_or("");
            request = request.basic_auth(username, Some(password));
        }
        "none" | "" => {}
        other => return Err(format!("unsupported auth type: {other}")),
    }
    Ok(request)
}

async fn get_text(
    client: &reqwest::Client,
    server: &ServerConfig,
    url: &str,
) -> Result<String, String> {
    let request = client
        .get(url)
        .timeout(Duration::from_millis(server.monitor.timeout_ms.max(100)));
    let request = apply_auth(request, server.monitor.auth.as_ref())?;
    let response = request.send().await.map_err(|err| {
        if err.is_timeout() {
            "timeout".to_string()
        } else {
            err.to_string()
        }
    })?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    response
        .text()
        .await
        .map_err(|err| format!("read body failed: {err}"))
}

// ============================================================================
// Beszel Agent（JSON + 点路径字段映射）
// ============================================================================

async fn collect_beszel(
    client: &reqwest::Client,
    server: &ServerConfig,
) -> Result<ServerMetrics, String> {
    let endpoint = require_endpoint(server)?;
    let request = client
        .get(endpoint.url())
        .timeout(Duration::from_millis(server.monitor.timeout_ms.max(100)));
    let request = apply_auth(request, server.monitor.auth.as_ref())?;
    let response = request.send().await.map_err(|err| {
        if err.is_timeout() {
            "timeout".to_string()
        } else {
            err.to_string()
        }
    })?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }

    let body: Value = response
        .json()
        .await
        .map_err(|err| format!("invalid JSON response: {err}"))?;
    let mapping = &server.monitor.field_mapping;

    let read_number = |key: &str| -> Option<f64> {
        mapping
            .get(key)
            .and_then(|path| json_path(&body, path))
            .and_then(value_as_f64)
    };
    let read_string = |key: &str| -> Option<String> {
        mapping
            .get(key)
            .and_then(|path| json_path(&body, path))
            .and_then(value_as_string)
    };

    Ok(ServerMetrics {
        os: read_string("os"),
        uptime_days: read_number("uptime_days"),
        cpu_percent: read_number("cpu_percent"),
        mem_percent: read_number("mem_percent"),
        disk_percent: read_number("disk_percent"),
        temperature_c: read_number("temperature_c"),
    })
}

fn json_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for segment in path.split('.') {
        if segment.is_empty() {
            return None;
        }
        current = current.get(segment)?;
    }
    Some(current)
}

fn value_as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn value_as_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

// ============================================================================
// Prometheus node_exporter（文本格式 + 常见指标解析）
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct CpuSample {
    idle: f64,
    total: f64,
}

#[derive(Debug, Clone)]
struct PromSample {
    labels: HashMap<String, String>,
    value: f64,
}

type PromSamples = HashMap<String, Vec<PromSample>>;

async fn collect_prometheus(
    client: &reqwest::Client,
    server: &ServerConfig,
    prev_cpu: &mut Option<CpuSample>,
) -> Result<ServerMetrics, String> {
    let endpoint = require_endpoint(server)?;
    let text = get_text(client, server, &endpoint.url()).await?;
    let samples = parse_prometheus(&text);
    Ok(metrics_from_node_exporter(&samples, server, prev_cpu))
}

fn metrics_from_node_exporter(
    samples: &PromSamples,
    server: &ServerConfig,
    prev_cpu: &mut Option<CpuSample>,
) -> ServerMetrics {
    let mapping = &server.monitor.field_mapping;
    let wants = |key: &str| mapping.is_empty() || mapping.contains_key(key);
    let mut metrics = ServerMetrics {
        os: Some(
            first_sample(samples, "node_uname_info")
                .and_then(|sample| sample.labels.get("sysname").cloned())
                .unwrap_or_else(|| "Linux".to_string()),
        ),
        ..Default::default()
    };

    if wants("uptime_days") {
        let now = first_value(samples, "node_time_seconds")
            .or_else(|| Some(Utc::now().timestamp() as f64));
        if let (Some(now), Some(boot)) = (now, first_value(samples, "node_boot_time_seconds")) {
            metrics.uptime_days = Some(((now - boot) / 86_400.0).max(0.0));
        }
    }

    if wants("cpu_percent") {
        let total = sum_values(samples, "node_cpu_seconds_total", |_| true);
        let idle = sum_values(samples, "node_cpu_seconds_total", |labels| {
            labels
                .get("mode")
                .map(|mode| mode == "idle")
                .unwrap_or(false)
        });
        if total > 0.0 {
            let current = CpuSample { idle, total };
            let value = match prev_cpu {
                Some(previous) if current.total > previous.total => {
                    let total_delta = current.total - previous.total;
                    let idle_delta = (current.idle - previous.idle).clamp(0.0, total_delta);
                    (1.0 - idle_delta / total_delta) * 100.0
                }
                _ => (1.0 - idle / total) * 100.0,
            };
            metrics.cpu_percent = Some(value.clamp(0.0, 100.0));
            *prev_cpu = Some(current);
        }
    }

    if wants("mem_percent") {
        if let (Some(available), Some(total)) = (
            first_value(samples, "node_memory_MemAvailable_bytes"),
            first_value(samples, "node_memory_MemTotal_bytes"),
        ) {
            if total > 0.0 {
                metrics.mem_percent = Some(((1.0 - available / total) * 100.0).clamp(0.0, 100.0));
            }
        }
    }

    if wants("disk_percent") {
        if let (Some(available), Some(total)) = (
            root_filesystem_value(samples, "node_filesystem_avail_bytes"),
            root_filesystem_value(samples, "node_filesystem_size_bytes"),
        ) {
            if total > 0.0 {
                metrics.disk_percent = Some(((1.0 - available / total) * 100.0).clamp(0.0, 100.0));
            }
        }
    }

    if wants("temperature_c") {
        metrics.temperature_c = first_value(samples, "node_hwmon_temp_celsius").map(|value| {
            if value > 150.0 {
                value / 1000.0
            } else {
                value
            }
        });
    }

    metrics
}

fn first_sample<'a>(samples: &'a PromSamples, name: &str) -> Option<&'a PromSample> {
    samples.get(name).and_then(|list| list.first())
}

fn first_value(samples: &PromSamples, name: &str) -> Option<f64> {
    first_sample(samples, name).map(|sample| sample.value)
}

fn sum_values(
    samples: &PromSamples,
    name: &str,
    predicate: impl Fn(&HashMap<String, String>) -> bool,
) -> f64 {
    samples
        .get(name)
        .map(|list| {
            list.iter()
                .filter(|sample| predicate(&sample.labels))
                .map(|sample| sample.value)
                .sum()
        })
        .unwrap_or(0.0)
}

fn root_filesystem_value(samples: &PromSamples, name: &str) -> Option<f64> {
    let list = samples.get(name)?;
    let sample = list
        .iter()
        .find(|sample| {
            sample
                .labels
                .get("mountpoint")
                .map(|m| m == "/")
                .unwrap_or(false)
        })
        .or_else(|| list.first())?;
    Some(sample.value)
}

fn parse_prometheus(text: &str) -> PromSamples {
    let mut samples: PromSamples = HashMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((name, labels, value)) = parse_prom_line(line) {
            samples
                .entry(name)
                .or_default()
                .push(PromSample { labels, value });
        }
    }
    samples
}

fn parse_prom_line(line: &str) -> Option<(String, HashMap<String, String>, f64)> {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index] != b'{' && !bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index == 0 {
        return None;
    }
    let name = line[..index].to_string();
    let mut labels = HashMap::new();

    if index < bytes.len() && bytes[index] == b'{' {
        let rest = &line[index + 1..];
        let close = find_label_end(rest)?;
        labels = parse_labels(&rest[..close]);
        index = index + 1 + close + 1; // 跳过 '}'
    }

    let value_token = line.get(index..)?.split_whitespace().next()?;
    let value = value_token.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some((name, labels, value))
}

fn find_label_end(text: &str) -> Option<usize> {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in text.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '}' {
            return Some(index);
        }
    }
    None
}

fn parse_labels(text: &str) -> HashMap<String, String> {
    let mut labels = HashMap::new();
    let mut rest = text.trim();

    while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix(',') {
            rest = stripped.trim_start();
            continue;
        }
        let Some(eq) = rest.find('=') else {
            break;
        };
        let key = rest[..eq].trim().to_string();
        let after_eq = rest[eq + 1..].trim_start();
        let Some(after_quote) = after_eq.strip_prefix('"') else {
            break;
        };

        let mut value = String::new();
        let mut escaped = false;
        let mut closing_index = None;
        for (index, ch) in after_quote.char_indices() {
            if escaped {
                value.push(match ch {
                    'n' => '\n',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                closing_index = Some(index);
                break;
            } else {
                value.push(ch);
            }
        }
        let Some(closing) = closing_index else {
            break;
        };
        if !key.is_empty() {
            labels.insert(key, value);
        }
        rest = after_quote[closing + 1..].trim_start();
    }

    labels
}

// ============================================================================
// SSH（调用系统 ssh 客户端执行配置中的命令）
// ============================================================================

async fn collect_ssh(server: &ServerConfig) -> Result<ServerMetrics, String> {
    let endpoint = require_endpoint(server)?;
    let auth = server
        .monitor
        .auth
        .as_ref()
        .ok_or_else(|| "ssh monitor 缺少 auth 配置".to_string())?;
    let username = auth
        .username
        .as_deref()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "ssh auth.username 不能为空".to_string())?;
    let key_path = auth
        .private_key_path
        .as_deref()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| "ssh auth.private_key_path 不能为空".to_string())?;
    if !Path::new(key_path).exists() {
        return Err(format!("ssh 私钥不存在: {key_path}"));
    }

    let command = |key: &str| -> Result<&str, String> {
        server
            .monitor
            .commands
            .get(key)
            .map(String::as_str)
            .filter(|cmd| !cmd.trim().is_empty())
            .ok_or_else(|| format!("ssh commands.{key} 不能为空"))
    };

    let script = format!(
        "printf '%s\\n' \"$({})\" \"$({})\" \"$({})\" \"$({})\" \"$({})\"",
        command("cpu")?,
        command("mem")?,
        command("disk")?,
        command("temp")?,
        command("uptime")?,
    );

    let request_timeout = Duration::from_millis(server.monitor.timeout_ms.max(500));
    let connect_timeout = request_timeout.as_secs().max(1);
    let target = format!("{username}@{}", endpoint.ip.trim());

    let output = timeout(
        request_timeout,
        tokio::process::Command::new("ssh")
            .arg("-i")
            .arg(key_path)
            .arg("-p")
            .arg(endpoint.port.to_string())
            .arg("-o")
            .arg("BatchMode=yes")
            .arg("-o")
            .arg("StrictHostKeyChecking=no")
            .arg("-o")
            .arg("UserKnownHostsFile=/dev/null")
            .arg("-o")
            .arg(format!("ConnectTimeout={connect_timeout}"))
            .arg(target)
            .arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output(),
    )
    .await
    .map_err(|_| "ssh timeout".to_string())?
    .map_err(|err| format!("failed to execute ssh: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "ssh exited with code {}: {}",
            output.status.code().unwrap_or(-1),
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() < 5 {
        return Err(format!("ssh 返回内容不足 5 行: {stdout:?}"));
    }

    let cpu = parse_number(lines[0]);
    let mem = parse_number(lines[1]);
    let disk = parse_number(lines[2]);
    let temp = parse_number(lines[3]);
    let uptime_sec = parse_number(lines[4]);

    Ok(ServerMetrics {
        os: Some("Linux".to_string()),
        uptime_days: uptime_sec.map(|seconds| seconds / 86_400.0),
        cpu_percent: cpu,
        mem_percent: mem,
        disk_percent: disk,
        temperature_c: temp,
    })
}

fn parse_number(text: &str) -> Option<f64> {
    let cleaned = text.trim().trim_start_matches('+');
    if let Ok(value) = cleaned.parse::<f64>() {
        return Some(value);
    }
    let end = cleaned
        .char_indices()
        .take_while(|(_, ch)| ch.is_ascii_digit() || *ch == '.' || *ch == '-')
        .map(|(index, ch)| index + ch.len_utf8())
        .last()?;
    cleaned[..end].parse::<f64>().ok()
}

fn clamp_percent(value: f64) -> f64 {
    round2(value.clamp(0.0, 100.0))
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prometheus_metrics_with_labels() {
        let text = r#"
# HELP node_cpu_seconds_total CPU seconds
node_cpu_seconds_total{cpu="0",mode="idle"} 100.5
node_cpu_seconds_total{cpu="0",mode="user"} 50.0
node_memory_MemTotal_bytes 1000
node_memory_MemAvailable_bytes 250
node_filesystem_avail_bytes{device="/dev/sda1",mountpoint="/"} 400
node_filesystem_size_bytes{device="/dev/sda1",mountpoint="/"} 1000
node_hwmon_temp_celsius{chip="x"} 42.5
"#;
        let samples = parse_prometheus(text);
        assert_eq!(samples["node_cpu_seconds_total"].len(), 2);
        assert_eq!(
            first_value(&samples, "node_memory_MemTotal_bytes"),
            Some(1000.0)
        );
        assert_eq!(
            root_filesystem_value(&samples, "node_filesystem_avail_bytes"),
            Some(400.0)
        );
        assert_eq!(first_value(&samples, "node_hwmon_temp_celsius"), Some(42.5));
    }

    #[test]
    fn json_path_reads_nested_fields() {
        let value: Value = serde_json::json!({
            "system": { "os": "Linux", "uptime_days": 7 },
            "cpu": { "usage_percent": 17.2 }
        });
        assert_eq!(
            json_path(&value, "system.os")
                .and_then(value_as_string)
                .as_deref(),
            Some("Linux")
        );
        assert_eq!(
            json_path(&value, "cpu.usage_percent").and_then(value_as_f64),
            Some(17.2)
        );
        assert!(json_path(&value, "system.missing").is_none());
    }

    #[test]
    fn ssh_number_parsing_handles_units() {
        assert_eq!(parse_number("17.2%"), Some(17.2));
        assert_eq!(parse_number("+35.0°C"), Some(35.0));
        assert_eq!(parse_number("1234"), Some(1234.0));
    }

    #[test]
    fn find_label_end_handles_quoted_braces() {
        let text = r#"path="/a}b",mountpoint="/"} 1"#;
        let end = find_label_end(text).unwrap();
        assert_eq!(&text[..end], r#"path="/a}b",mountpoint="/""#);
    }
}
