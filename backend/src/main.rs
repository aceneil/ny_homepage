mod api;
mod collectors;
mod config;
mod models;
mod state;

use std::{net::SocketAddr, path::PathBuf};

use anyhow::{bail, Context, Result};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::{config::AppConfig, state::AppState};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    let config_path = resolve_config_path(std::env::args().nth(1))?;
    let config = AppConfig::load(&config_path).await?;
    tracing::info!(
        config = %config.config_path.display(),
        data_dir = %config.data_dir.display(),
        keys_dir = %config.keys_dir.display(),
        "configuration loaded"
    );
    let host = std::env::var("HOMEPAGE_HOST")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| config.server.host.clone());
    let port = std::env::var("HOMEPAGE_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .unwrap_or(config.server.port);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("无效的监听地址: {host}:{port}"))?;

    let state = AppState::new(config)?;
    collectors::spawn_supervisor(state.clone(), state.reload_receiver());

    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("监听 {addr} 失败"))?;

    tracing::info!("Homepage backend listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("Axum server error")?;

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("homepage_backend=info,tower_http=info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();
}

/// 配置文件查找顺序：命令行参数 > `HOMEPAGE_CONFIG` 环境变量 > `config/config.toml` > `backend/config/config.toml`。
fn resolve_config_path(arg: Option<String>) -> Result<PathBuf> {
    if let Some(arg) = arg {
        let path = PathBuf::from(arg);
        if !path.exists() {
            bail!("配置文件不存在: {}", path.display());
        }
        return Ok(path);
    }

    if let Ok(env_path) = std::env::var("HOMEPAGE_CONFIG") {
        let path = PathBuf::from(env_path);
        if !path.exists() {
            bail!("HOMEPAGE_CONFIG 指向的配置文件不存在: {}", path.display());
        }
        return Ok(path);
    }

    for candidate in ["config/config.toml", "backend/config/config.toml"] {
        let path = PathBuf::from(candidate);
        if path.exists() {
            return Ok(path);
        }
    }

    bail!("未找到配置文件，请在 backend/ 下运行或传入 config/config.toml 路径")
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "failed to install Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }

    tracing::info!("shutdown signal received, stopping server");
}
