use std::{convert::Infallible, time::Duration};

use async_stream::stream;
use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::Stream;
use tokio::sync::broadcast::error::RecvError;

use crate::{models::DashboardEvent, state::AppState};

/// `GET /api/stream`：SSE 实时推送。
/// 连接建立后先推送一份完整 snapshot，之后转发增量事件；客户端消费过慢时补发最新全量快照。
pub async fn stream_snapshot(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut receiver = state.subscribe();
    let initial = DashboardEvent::Snapshot(state.snapshot().await);
    let heartbeat_secs = state.config.read().await.sse.heartbeat_sec.max(5);
    let stream_state = state.clone();

    let stream = stream! {
        match event_to_sse(initial) {
            Ok(event) => yield Ok(event),
            Err(err) => {
                tracing::error!(error = %err, "failed to serialize initial snapshot for SSE");
            }
        }

        loop {
            match receiver.recv().await {
                Ok(event) => {
                    match event_to_sse(event) {
                        Ok(sse_event) => yield Ok(sse_event),
                        Err(err) => {
                            tracing::warn!(error = %err, "failed to serialize SSE event");
                        }
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "SSE client lagged; sending fresh snapshot");
                    let snapshot = DashboardEvent::Snapshot(stream_state.snapshot().await);
                    if let Ok(sse_event) = event_to_sse(snapshot) {
                        yield Ok(sse_event);
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(heartbeat_secs))
            .text("keep-alive"),
    )
}

fn event_to_sse(event: DashboardEvent) -> Result<Event, serde_json::Error> {
    let name = event.name();
    let data = serde_json::to_string(&event)?;
    Ok(Event::default().event(name).data(data))
}
