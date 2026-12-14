use axum::{extract::State, Json};

use crate::{models::DashboardSnapshot, state::AppState};

/// `GET /api/snapshot`：首屏全量快照。
pub async fn get_snapshot(State(state): State<AppState>) -> Json<DashboardSnapshot> {
    Json(state.snapshot().await)
}
