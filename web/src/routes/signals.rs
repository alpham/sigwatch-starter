use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;

use crate::{models::SignalRow, state::AppState};

#[derive(Deserialize)]
pub(crate) struct Filter {
    sig: Option<i64>,
    q: Option<String>,
}

pub(crate) async fn list_signals(
    State(st): State<AppState>,
    Query(f): Query<Filter>,
) -> Json<Vec<SignalRow>> {
    let rows = sqlx::query_as::<_, SignalRow>(
        "SELECT id, ts, sig, sender_pid, sender_comm, target_pid, target_comm, alert
            FROM signals
            WHERE (?1 IS NULL OR sig = ?1)
              AND (?2 IS NULL OR sender_comm LIKE '%' || ?2 || '%'
                                OR target_comm LIKE '%' || ?2 || '%')
            ORDER BY id DESC LIMIT 200",
    )
    .bind(f.sig)
    .bind(f.q)
    .fetch_all(&st.db)
    .await
    .unwrap_or_default();
    Json(rows)
}
