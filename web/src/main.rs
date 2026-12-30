mod ai;
mod chain;
mod config;
mod models;
mod routes;
mod state;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use state::AppState;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = config::load()?;
    anyhow::ensure!(
        std::path::Path::new(routes::UI_DIR)
            .join("index.html")
            .exists(),
        "no index.html in {}",
        routes::UI_DIR
    );

    let opts = SqliteConnectOptions::new()
        .filename(&cfg.web.db_path)
        .read_only(true);
    let db = SqlitePoolOptions::new().connect_with(opts).await?;

    let listen_port = &cfg.web.listen;
    let listener = tokio::net::TcpListener::bind(listen_port).await?;

    println!("listening on http://{listen_port}");

    let state = AppState {
        db,
        cfg: Arc::new(cfg),
        http: reqwest::Client::new(),
    };
    axum::serve(listener, routes::router().with_state(state)).await?;
    Ok(())
}
