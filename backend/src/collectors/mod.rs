pub mod beszel;
pub mod docker;
pub mod host;
pub mod probe;
pub mod weather;

use std::time::Duration;

use tokio::{sync::watch, task::JoinSet};
use tracing::{debug, info, warn};

use crate::{config::AppConfig, state::AppState};

/// Collector supervisor：
/// - 启动探活、本机监控、远程服务器采集与天气任务；
/// - 监听 `reload_tx`，在 `/api/config` 更新后让旧 JoinSet 析构（自动 abort）并以新配置重启。
pub fn spawn_supervisor(state: AppState, mut reload_rx: watch::Receiver<u64>) {
    tokio::spawn(async move {
        'outer: loop {
            let config = state.config.read().await.clone();
            let mut tasks: JoinSet<()> = JoinSet::new();
            spawn_cycle(&state, &config, &mut tasks);

            info!(
                services = config.docker.services.len(),
                bookmarks = config.docker.bookmarks.len(),
                servers = config.nodes.servers.len(),
                local_host = config.nodes.local_host.is_some(),
                weather = config.weather.enabled && config.weather_location.is_some(),
                "collectors started"
            );

            loop {
                tokio::select! {
                    changed = reload_rx.changed() => {
                        if changed.is_err() {
                            break 'outer;
                        }
                        info!("config changed, restarting collectors");
                        // 离开内层循环后 JoinSet 被 drop，其管理的任务会被自动 abort
                        break;
                    }
                    joined = tasks.join_next() => {
                        match joined {
                            Some(Ok(())) => {
                                debug!("a collector task finished");
                            }
                            Some(Err(err)) if err.is_cancelled() => {}
                            Some(Err(err)) => {
                                warn!(error = %err, "collector task panicked or was cancelled");
                            }
                            None => {
                                warn!("all collector tasks finished; restarting in 1s");
                                tokio::time::sleep(Duration::from_secs(1)).await;
                                break;
                            }
                        }
                    }
                }
            }
        }
    });
}

fn spawn_cycle(state: &AppState, config: &AppConfig, tasks: &mut JoinSet<()>) {
    // 服务 / 书签并发探活（内部再使用 JoinSet + Semaphore）
    tasks.spawn(probe::run(state.clone()));

    // 本机 sysinfo 指标
    if let Some(local) = config.nodes.local_host.clone() {
        tasks.spawn(host::run(state.clone(), local, config.host.clone()));
    }

    // 远程服务器采集任务
    for server in &config.nodes.servers {
        tasks.spawn(beszel::run(state.clone(), server.clone()));
    }

    // 天气抓取与缓存（位置等隐私信息来自 data/weather.json）
    if config.weather.enabled {
        if let Some(location) = config.weather_location.clone() {
            tasks.spawn(weather::run(
                state.clone(),
                config.weather.clone(),
                location,
            ));
        }
    }
}
