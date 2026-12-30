use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    ai::{haiku, jev},
    state::AppState,
};

#[derive(Deserialize, Debug)]
pub(crate) struct JudgeReq {
    explanation: String,
}

pub(crate) async fn explain(State(st): State<AppState>, Path(id): Path<i64>) -> Json<Value> {
    match haiku::ask(&st, id).await {
        Ok(text) => Json(json!({ "text": text })),
        Err(err) => Json(json!({ "error": err.to_string() })),
    }
}

pub(crate) async fn judge(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<JudgeReq>,
) -> Json<Value> {
    match jev::ask(&st, id, &req.explanation).await {
        Ok(verdict) => Json(verdict),
        Err(err) => Json(json!({"error": err.to_string() })),
    }
}
