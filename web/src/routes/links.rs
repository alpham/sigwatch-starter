use axum::{Json, extract::State};

use crate::{models::LinkRow, state::AppState};

pub(crate) async fn list_links(State(st): State<AppState>) -> Json<Vec<LinkRow>> {
    let rows = sqlx::query_as::<_, LinkRow>(
        "SELECT id, ts, app_pid, app, pid, cmdline, suspects
           FROM links ORDER BY id DESC LIMIT 200",
    )
    .fetch_all(&st.db)
    .await
    .unwrap_or_else(|err| {
        eprintln!("list_links failed: {err}");
        Vec::new()
    });
    Json(rows)
}
