use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use common::{ProcEvent, ProcKind};
use protocol::SdkMsg;
use serde::Serialize;
use sqlx::SqlitePool;

const DECIDE_AFTER: Duration = Duration::from_millis(200);
pub(crate) const KEEP: Duration = Duration::from_secs(10);
const MAX_REQUESTS: usize = 10_000;

pub(crate) type SharedLinks = Arc<Mutex<Links>>;

#[derive(Default)]
pub(crate) struct Links {
    next_conn: u64,
    conns: HashMap<u64, Conn>,
    origins: HashMap<u32, Origin>,
}

struct Conn {
    app_pid: u32,
    active: HashMap<String, Request>,
    ended: VecDeque<Request>,
}

#[derive(Clone, Serialize)]
struct Request {
    id: String,
    client: String,
    start_ns: u64,
    end_ns: Option<u64>,
}

#[derive(Clone)]
struct Origin {
    app_pid: u32,
    fork_ns: u64,
    suspects: Arc<OnceLock<Vec<Request>>>,
}

impl Request {
    fn covers(&self, ts_ns: u64) -> bool {
        self.start_ns <= ts_ns && self.end_ns.is_none_or(|end| ts_ns <= end)
    }
}

impl Links {
    pub(crate) fn connect(&mut self, app_pid: u32) -> u64 {
        self.next_conn += 1;
        self.conns.insert(
            self.next_conn,
            Conn {
                app_pid,
                active: HashMap::new(),
                ended: VecDeque::new(),
            },
        );
        self.next_conn
    }

    pub(crate) fn disconnect(&mut self, conn: u64) {
        self.conns.remove(&conn);
    }

    pub(crate) fn message(&mut self, conn: u64, msg: SdkMsg) {
        let Some(conn) = self.conns.get_mut(&conn) else {
            return;
        };
        match msg {
            SdkMsg::RequestStart {
                request_id,
                ts_ns,
                client,
                ..
            } => {
                if conn.active.len() >= MAX_REQUESTS {
                    return;
                }
                let request = Request {
                    id: request_id.clone(),
                    client,
                    start_ns: ts_ns,
                    end_ns: None,
                };
                conn.active.insert(request_id, request);
            }
            SdkMsg::RequestEnd { request_id, ts_ns } => {
                let Some(mut request) = conn.active.remove(&request_id) else {
                    return;
                };
                request.end_ns = Some(ts_ns);
                conn.ended.push_back(request);
                conn.forget_old(ts_ns);
            }
        }
    }

    fn fork(&mut self, parent: u32, child: u32, ts_ns: u64) {
        let origin = if self.conns.values().any(|c| c.app_pid == parent) {
            Some(Origin {
                app_pid: parent,
                fork_ns: ts_ns,
                suspects: Arc::default(),
            })
        } else {
            self.origins.get(&parent).cloned()
        };
        match origin {
            Some(origin) => self.origins.insert(child, origin),
            None => self.origins.remove(&child),
        };
    }

    fn suspects(&self, origin: &Origin) -> Vec<Request> {
        self.conns
            .values()
            .filter(|c| c.app_pid == origin.app_pid)
            .flat_map(|c| c.active.values().chain(&c.ended))
            .filter(|r| r.covers(origin.fork_ns))
            .cloned()
            .collect()
    }
}

impl Conn {
    fn forget_old(&mut self, now_ns: u64) {
        let oldest = now_ns.saturating_sub(KEEP.as_nanos() as u64);
        while self
            .ended
            .front()
            .is_some_and(|r| self.ended.len() > MAX_REQUESTS || r.end_ns < Some(oldest))
        {
            self.ended.pop_front();
        }
    }
}

pub(crate) fn observe(links: &SharedLinks, db: &SqlitePool, batch: &[ProcEvent]) {
    for e in batch {
        match ProcKind::try_from(e.kind) {
            Ok(ProcKind::Fork) => links.lock().unwrap().fork(e.ppid, e.pid, e.ts_ns),
            Ok(ProcKind::Exec) => {
                let origin = links.lock().unwrap().origins.get(&e.pid).cloned();
                if let Some(origin) = origin {
                    let what = crate::cmdline(e.pid)
                        .unwrap_or_else(|| crate::cstr(&e.filename).to_string());
                    tokio::spawn(report(links.clone(), db.clone(), origin, e.pid, what));
                }
            }
            Ok(ProcKind::Exit) => {
                links.lock().unwrap().origins.remove(&e.pid);
            }
            Err(_) => {}
        }
    }
}

async fn report(links: SharedLinks, db: SqlitePool, origin: Origin, pid: u32, what: String) {
    tokio::time::sleep(DECIDE_AFTER).await;
    let suspects = origin
        .suspects
        .get_or_init(|| links.lock().unwrap().suspects(&origin));

    let verdict = match suspects.len() {
        0 => "no request in flight",
        1 => "one suspect",
        _ => "ambiguous",
    };
    println!(
        "[link] app={} started pid={pid} {what:?}: {verdict}",
        origin.app_pid
    );
    for r in suspects {
        println!("[link]   request {:?} from {:?}", r.id, r.client);
    }

    let app = crate::cmdline(origin.app_pid).unwrap_or_else(|| "?".to_string());
    let saved = sqlx::query(
        "INSERT INTO links (app_pid, app, pid, cmdline, suspects) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(origin.app_pid)
    .bind(app)
    .bind(pid)
    .bind(what)
    .bind(serde_json::json!(suspects).to_string())
    .execute(&db)
    .await;
    if let Err(err) = saved {
        eprintln!("[link] save failed: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: u32 = 100;

    fn start(links: &mut Links, conn: u64, id: &str, ts_ns: u64) {
        let msg = SdkMsg::RequestStart {
            request_id: id.into(),
            ts_ns,
            tid: APP,
            client: format!("10.0.0.5:{id}"),
            session: None,
        };
        links.message(conn, msg);
    }

    fn end(links: &mut Links, conn: u64, id: &str, ts_ns: u64) {
        let msg = SdkMsg::RequestEnd {
            request_id: id.into(),
            ts_ns,
        };
        links.message(conn, msg);
    }

    fn suspect_ids(links: &Links, pid: u32) -> Vec<String> {
        let mut ids: Vec<_> = links
            .suspects(&links.origins[&pid])
            .into_iter()
            .map(|r| r.id)
            .collect();
        ids.sort();
        ids
    }

    #[test]
    fn only_requests_in_flight_at_the_fork_are_suspects() {
        let mut links = Links::default();
        let conn = links.connect(APP);
        start(&mut links, conn, "1", 10);
        start(&mut links, conn, "2", 20);
        end(&mut links, conn, "2", 30);
        start(&mut links, conn, "3", 50);

        links.fork(APP, 200, 25);
        links.fork(APP, 201, 40);

        assert_eq!(suspect_ids(&links, 200), ["1", "2"]);
        assert_eq!(suspect_ids(&links, 201), ["1"]);
    }

    #[test]
    fn grandchild_keeps_the_first_fork() {
        let mut links = Links::default();
        let conn = links.connect(APP);
        start(&mut links, conn, "1", 10);
        links.fork(APP, 200, 20);
        end(&mut links, conn, "1", 30);
        links.fork(200, 300, 500);

        assert_eq!(suspect_ids(&links, 300), ["1"]);
    }

    #[test]
    fn unrelated_and_reused_pids_have_no_origin() {
        let mut links = Links::default();
        links.connect(APP);
        links.fork(1, 200, 10);
        assert!(!links.origins.contains_key(&200));

        links.fork(APP, 300, 20);
        links.fork(1, 300, 30);
        assert!(!links.origins.contains_key(&300));
    }
}
