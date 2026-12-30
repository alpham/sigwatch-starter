mod worker;

use std::{
    io,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    thread,
};

use protocol::SdkMsg;
use tokio::sync::mpsc;

const QUEUE: usize = 1024;

pub struct Client {
    tx: mpsc::Sender<SdkMsg>,
    next_id: AtomicU64,
    dropped: AtomicU64,
}

impl Client {
    pub fn start(socket_path: PathBuf) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel(QUEUE);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        thread::Builder::new()
            .name("bpf-agent-sdk".into())
            .spawn(move || rt.block_on(worker::run(socket_path, rx)))?;
        Ok(Self {
            tx,
            next_id: AtomicU64::new(1),
            dropped: AtomicU64::new(0),
        })
    }

    pub fn request_start(&self, host: &str, port: u16, session: Option<String>) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.send(SdkMsg::RequestStart {
            request_id: id.to_string(),
            ts_ns: now_ns(),
            tid: unsafe { libc::gettid() } as u32,
            client: format_client(host, port),
            session,
        });
        id
    }

    pub fn request_end(&self, id: u64) {
        self.send(SdkMsg::RequestEnd {
            request_id: id.to_string(),
            ts_ns: now_ns(),
        });
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    fn send(&self, msg: SdkMsg) {
        if self.tx.try_send(msg).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn now_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

fn format_client(host: &str, port: u16) -> String {
    match host.parse::<IpAddr>() {
        Ok(ip) => SocketAddr::new(ip.to_canonical(), port).to_string(),
        Err(_) => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_v4_and_v6() {
        assert_eq!(format_client("10.0.0.5", 51234), "10.0.0.5:51234");
        assert_eq!(format_client("::1", 51234), "[::1]:51234");
        assert_eq!(format_client("::ffff:10.0.0.5", 51234), "10.0.0.5:51234");
        assert_eq!(format_client("", 0), "unknown");
    }

    #[test]
    fn full_queue_drops_without_blocking() {
        let client = Client::start("/nonexistent/agent.sock".into()).unwrap();
        for _ in 0..QUEUE + 10 {
            client.request_end(1);
        }
        assert_eq!(client.dropped(), 10);
    }
}
