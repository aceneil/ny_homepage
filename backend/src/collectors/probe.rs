use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::Utc;
use reqwest::Method;
use tokio::{sync::Semaphore, task::JoinSet, time::timeout};
use tracing::warn;

use crate::{
    collectors::docker,
    models::{ProbeTargetConfig, ServiceStatus},
    state::AppState,
};

struct ProbeOutcome {
    ok: bool,
    status: String,
    error: Option<String>,
}

/// 并发探活：每个 service / bookmark 一个长期任务，通过 JoinSet 管理并受 Semaphore 限制并发。
pub async fn run(state: AppState) {
    let (services, bookmarks, max_concurrency) = {
        let config = state.config.read().await;
        (
            config.docker.services.clone(),
            config.docker.bookmarks.clone(),
            config.probe.max_concurrency.max(1),
        )
    };

    let semaphore = Arc::new(Semaphore::new(max_concurrency));
    let mut tasks = JoinSet::new();

    for target in services {
        tasks.spawn(probe_loop(state.clone(), target, false, semaphore.clone()));
    }
    for target in bookmarks {
        tasks.spawn(probe_loop(state.clone(), target, true, semaphore.clone()));
    }

    while let Some(result) = tasks.join_next().await {
        if let Err(err) = result {
            warn!(error = %err, "probe task stopped unexpectedly");
        }
    }
}

async fn probe_loop(
    state: AppState,
    target: ProbeTargetConfig,
    is_bookmark: bool,
    semaphore: Arc<Semaphore>,
) {
    let interval = Duration::from_secs(target.monitor.interval_sec.max(1));
    loop {
        let mut status = {
            let _permit = semaphore.acquire().await.ok();
            probe_once(&state.http, &target).await
        };
        // 配置了 monitor.container 时，额外探测对应 Docker 容器的 CPU / 内存占用
        if let Some(container) = target.monitor.container.as_deref() {
            match docker::container_stats(&state.docker_socket, container).await {
                Ok(stats) => {
                    status.cpu_percent = Some(stats.cpu_percent);
                    status.mem_used_bytes = Some(stats.mem_used_bytes);
                    status.mem_limit_bytes = Some(stats.mem_limit_bytes);
                }
                Err(err) => {
                    tracing::debug!(
                        service = %target.id,
                        container,
                        error = %err,
                        "docker container stats unavailable"
                    );
                }
            }
        }
        if is_bookmark {
            state.update_bookmark(status).await;
        } else {
            state.update_service(status).await;
        }
        tokio::time::sleep(interval).await;
    }
}

pub async fn probe_once(client: &reqwest::Client, target: &ProbeTargetConfig) -> ServiceStatus {
    let started = Instant::now();
    let result = match target.monitor.kind.as_str() {
        "http" => probe_http(client, target).await,
        "tcp" => probe_tcp(target).await,
        other => Err(format!("unsupported monitor type: {other}")),
    };
    let latency_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(outcome) => ServiceStatus {
            id: target.id.clone(),
            name: target.name.clone(),
            category: target.category.clone(),
            icon: target.icon.clone(),
            color: target.color.clone(),
            container: target.monitor.container.clone(),
            endpoint: Some(target.endpoint.host_port()),
            url: Some(target.project_url()),
            ok: outcome.ok,
            status: outcome.status,
            latency_ms,
            cpu_percent: None,
            mem_used_bytes: None,
            mem_limit_bytes: None,
            error: outcome.error,
            checked_at: Some(Utc::now()),
        },
        Err(err) => ServiceStatus {
            id: target.id.clone(),
            name: target.name.clone(),
            category: target.category.clone(),
            icon: target.icon.clone(),
            color: target.color.clone(),
            container: target.monitor.container.clone(),
            endpoint: Some(target.endpoint.host_port()),
            url: Some(target.project_url()),
            ok: false,
            status: "ERROR".to_string(),
            latency_ms,
            cpu_percent: None,
            mem_used_bytes: None,
            mem_limit_bytes: None,
            error: Some(err),
            checked_at: Some(Utc::now()),
        },
    }
}

async fn probe_http(
    client: &reqwest::Client,
    target: &ProbeTargetConfig,
) -> Result<ProbeOutcome, String> {
    let method = Method::from_bytes(target.monitor.method.trim().to_uppercase().as_bytes())
        .map_err(|e| format!("invalid HTTP method: {e}"))?;
    let request_timeout = Duration::from_millis(target.monitor.timeout_ms.max(100));

    let mut request = client
        .request(method, target.endpoint.url())
        .timeout(request_timeout);
    for (key, value) in &target.monitor.headers {
        request = request.header(key, value);
    }

    let response = request.send().await.map_err(|err| {
        if err.is_timeout() {
            "timeout".to_string()
        } else {
            err.to_string()
        }
    })?;

    let status = response.status();
    let code = status.as_u16();
    let expected = &target.monitor.expected_status;
    let expected_ok = if expected.is_empty() {
        code < 400
    } else {
        expected.contains(&code)
    };
    let ok = expected_ok || (target.monitor.treat_403_as_ok && code == 403);
    let label = match status.canonical_reason() {
        Some(reason) => format!("{code} {reason}"),
        None => code.to_string(),
    };

    Ok(ProbeOutcome {
        ok,
        status: label,
        error: None,
    })
}

async fn probe_tcp(target: &ProbeTargetConfig) -> Result<ProbeOutcome, String> {
    let request_timeout = Duration::from_millis(target.monitor.timeout_ms.max(100));
    let host = target.endpoint.ip.trim();
    let port = target.endpoint.port;

    match timeout(
        request_timeout,
        tokio::net::TcpStream::connect((host, port)),
    )
    .await
    {
        Ok(Ok(_stream)) => Ok(ProbeOutcome {
            ok: true,
            status: "OPEN".to_string(),
            error: None,
        }),
        Ok(Err(err)) => Err(format!("connect failed: {err}")),
        Err(_) => Err("timeout".to_string()),
    }
}
