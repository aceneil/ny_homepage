use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// 单个 Docker 容器的即时资源占用。
#[derive(Debug, Clone, Copy)]
pub struct ContainerStats {
    pub cpu_percent: f64,
    pub mem_used_bytes: u64,
    pub mem_limit_bytes: u64,
}

/// 通过 Docker Engine API（Unix socket）读取 `GET /containers/{name}/stats?stream=false`。
pub async fn container_stats(socket: &str, container: &str) -> Result<ContainerStats, String> {
    let container = container.trim();
    if container.is_empty() {
        return Err("container name is empty".to_string());
    }
    let encoded = percent_encode(container);
    let path = format!("/containers/{encoded}/stats?stream=false");

    let raw = tokio::time::timeout(Duration::from_secs(3), unix_http_get(socket, &path))
        .await
        .map_err(|_| "docker socket request timeout".to_string())??;
    let (status, body) = parse_http_response(&raw)?;
    if status != 200 {
        let message: String = String::from_utf8_lossy(&body).chars().take(200).collect();
        return Err(format!("docker API HTTP {status}: {message}"));
    }
    let value: Value =
        serde_json::from_slice(&body).map_err(|err| format!("invalid docker stats JSON: {err}"))?;
    Ok(compute_stats(&value))
}

async fn unix_http_get(socket: &str, path: &str) -> Result<Vec<u8>, String> {
    let mut stream = tokio::net::UnixStream::connect(socket)
        .await
        .map_err(|err| format!("connect docker socket `{socket}` failed: {err}"))?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|err| format!("write docker API request failed: {err}"))?;
    stream
        .flush()
        .await
        .map_err(|err| format!("flush docker API request failed: {err}"))?;
    let mut buffer = Vec::new();
    stream
        .read_to_end(&mut buffer)
        .await
        .map_err(|err| format!("read docker API response failed: {err}"))?;
    Ok(buffer)
}

fn parse_http_response(raw: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let header_end = find_bytes(raw, b"\r\n\r\n")
        .ok_or_else(|| "invalid docker API response (missing headers)".to_string())?;
    let header_text = std::str::from_utf8(&raw[..header_end])
        .map_err(|_| "invalid docker API response headers".to_string())?;
    let mut lines = header_text.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| format!("invalid docker API status line: {status_line}"))?;

    let chunked = lines.any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });
    let body = &raw[header_end + 4..];
    if chunked {
        Ok((status, decode_chunked(body)?))
    } else {
        Ok((status, body.to_vec()))
    }
}

fn decode_chunked(mut data: &[u8]) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    loop {
        let line_end = find_bytes(data, b"\r\n")
            .ok_or_else(|| "invalid chunked response (missing size line)".to_string())?;
        let size_text = std::str::from_utf8(&data[..line_end])
            .map_err(|_| "invalid chunk size".to_string())?;
        let size_text = size_text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| format!("invalid chunk size `{size_text}`"))?;
        data = &data[line_end + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size + 2 {
            return Err("truncated chunked response".to_string());
        }
        output.extend_from_slice(&data[..size]);
        data = &data[size + 2..];
    }
    Ok(output)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn compute_stats(value: &Value) -> ContainerStats {
    let cpu_total = value
        .pointer("/cpu_stats/cpu_usage/total_usage")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let pre_cpu_total = value
        .pointer("/precpu_stats/cpu_usage/total_usage")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let system_total = value
        .pointer("/cpu_stats/system_cpu_usage")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let pre_system_total = value
        .pointer("/precpu_stats/system_cpu_usage")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let online_cpus = value
        .pointer("/cpu_stats/online_cpus")
        .and_then(Value::as_u64)
        .or_else(|| {
            value
                .pointer("/cpu_stats/cpu_usage/percpu_usage")
                .and_then(Value::as_array)
                .map(|items| items.len() as u64)
        })
        .filter(|count| *count > 0)
        .unwrap_or(1);

    let cpu_delta = cpu_total.saturating_sub(pre_cpu_total) as f64;
    let system_delta = system_total.saturating_sub(pre_system_total) as f64;
    let cpu_percent = if system_delta > 0.0 && cpu_delta >= 0.0 {
        (cpu_delta / system_delta) * online_cpus as f64 * 100.0
    } else {
        0.0
    };

    let memory_usage = value
        .pointer("/memory_stats/usage")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cache = value
        .pointer("/memory_stats/stats/cache")
        .and_then(Value::as_u64)
        .or_else(|| {
            value
                .pointer("/memory_stats/stats/inactive_file")
                .and_then(Value::as_u64)
        })
        .unwrap_or(0);
    let mem_limit_bytes = value
        .pointer("/memory_stats/limit")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    ContainerStats {
        cpu_percent: round2(cpu_percent.clamp(0.0, 100.0 * online_cpus as f64)),
        mem_used_bytes: memory_usage.saturating_sub(cache),
        mem_limit_bytes: mem_limit_bytes,
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
