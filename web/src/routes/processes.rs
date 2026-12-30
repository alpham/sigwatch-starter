use axum::{Json, extract::State};

use crate::{models::ProcRow, state::AppState};

pub(crate) async fn list_processes(State(st): State<AppState>) -> Json<Vec<ProcRow>> {
    let rows = sqlx::query_as::<_, ProcRow>(
        "SELECT id, pid, ppid, comm, start_ns, end_ns, started_at, lost, exe, cmdline
              FROM processes
              WHERE ppid != 2
              ORDER BY id DESC LIMIT 500",
    )
    .fetch_all(&st.db)
    .await
    .unwrap_or_default();
    Json(rows)
}
