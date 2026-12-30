use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ProcRow {
    pub id: i64,
    pub pid: i64,
    pub ppid: i64,
    pub comm: String,
    pub start_ns: i64,
    pub end_ns: Option<i64>,
    pub started_at: String,
    pub lost: i64,
    pub exe: Option<String>,
    pub cmdline: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct SignalRow {
    pub id: i64,
    pub ts: String,
    pub sig: i64,
    pub sender_pid: i64,
    pub sender_comm: String,
    pub target_pid: i64,
    pub target_comm: String,
    pub alert: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct LinkRow {
    pub id: i64,
    pub ts: String,
    pub app_pid: i64,
    pub app: String,
    pub pid: i64,
    pub cmdline: String,
    pub suspects: String,
}
