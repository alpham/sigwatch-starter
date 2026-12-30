mod config;
mod linker;
mod sdk_listener;

use aya::programs::TracePoint;
#[rustfmt::skip]
use log::{debug, warn};
use aya::maps::{HashMap, RingBuf};
use common::{ProcEvent, ProcKind, SignalEvent};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use tokio::io::unix::AsyncFd;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = config::load()?;
    unsafe { libc::umask(0o007) };
    env_logger::init();

    // Bump the memlock rlimit. This is needed for older kernels that don't use the
    // new memcg based accounting, see https://lwn.net/Articles/837122/
    let rlim = libc::rlimit {
        rlim_cur: libc::RLIM_INFINITY,
        rlim_max: libc::RLIM_INFINITY,
    };
    let ret = unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &rlim) };
    if ret != 0 {
        debug!("remove limit on locked memory failed, ret is: {ret}");
    }

    // This will include your eBPF object file as raw bytes at compile-time and load it at
    // runtime. This approach is recommended for most real-world use cases. If you would
    // like to specify the eBPF program at runtime rather than at compile-time, you can
    // reach for `Bpf::load_file` instead.
    let mut ebpf = aya::Ebpf::load(aya::include_bytes_aligned!(concat!(
        env!("OUT_DIR"),
        "/ebpf"
    )))?;
    match aya_log::EbpfLogger::init(&mut ebpf) {
        Err(e) => {
            // This can happen if you remove all log statements from your eBPF program.
            warn!("failed to initialize eBPF logger: {e}");
        }
        Ok(logger) => {
            // SAFETY: The logger owns its file descriptor, which stays open and unchanged
            // while the AsyncFd owns it. We only flush the logger, never replace it.
            let mut logger = unsafe {
                tokio::io::unix::AsyncFd::register_with_interest(
                    logger,
                    tokio::io::Interest::READABLE,
                )
            }?;
            tokio::task::spawn(async move {
                loop {
                    let mut guard = logger.readable_mut().await.unwrap();
                    guard.get_inner_mut().flush();
                    guard.clear_ready();
                }
            });
        }
    }
    if cfg.probes.signals {
        let program: &mut TracePoint = ebpf.program_mut("entrypoint").unwrap().try_into()?;
        program.load()?;
        program.attach("signal", "signal_generate")?;
    }

    {
        let mut protected: HashMap<_, [u8; 16], u8> =
            HashMap::try_from(ebpf.map_mut("PROTECTED").unwrap())?;
        for name in &cfg.rules.protected {
            let mut key = [0u8; 16];
            let n = name.len().min(15);
            key[..n].copy_from_slice(&name.as_bytes()[..n]);
            protected.insert(key, 1u8, 0)?;
            println!("protecting: {name}");
        }
    }

    if cfg.probes.processes {
        for (name, category, tp) in [
            ("proc_fork", "task", "task_newtask"),
            ("proc_exec", "sched", "sched_process_exec"),
            ("proc_exit", "sched", "sched_process_exit"),
        ] {
            let p: &mut TracePoint = ebpf.program_mut(name).unwrap().try_into()?;
            p.load()?;
            p.attach(category, tp)?;
        }
    }

    let opts = SqliteConnectOptions::new()
        .filename(&cfg.storage.db_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);

    let db = SqlitePoolOptions::new().connect_with(opts).await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    close_stale(&db).await?;

    let listener = sdk_listener::bind(&cfg.sdk_listener.socket_path)?;
    println!("sdk socket: {}", cfg.sdk_listener.socket_path.display());
    let links = linker::SharedLinks::default();
    tokio::spawn(sdk_listener::serve(listener, links.clone()));

    let procs = RingBuf::try_from(ebpf.take_map("PROC_EVENTS").unwrap())?;
    let mut procs = unsafe { AsyncFd::register(procs) }.map_err(std::io::Error::from)?;
    let proc_db = db.clone();
    let proc_link = links.clone();

    tokio::spawn(async move {
        loop {
            let mut batch: Vec<ProcEvent> = Vec::new();
            {
                let mut guard = procs.readable_mut().await.unwrap();
                let rb = guard.get_inner_mut();
                while let Some(item) = rb.next() {
                    let e: ProcEvent =
                        unsafe { core::ptr::read_unaligned(item.as_ptr() as *const ProcEvent) };
                    batch.push(e);
                }
                guard.clear_ready();
            }
            linker::observe(&proc_link, &proc_db, &batch);
            if let Err(err) = store_procs(&proc_db, &batch).await {
                eprintln!("store_procs failed: {err}");
            }
        }
    });

    let ring = RingBuf::try_from(ebpf.take_map("EVENTS").unwrap())?;
    let mut ring = unsafe { AsyncFd::register(ring) }.map_err(std::io::Error::from)?;

    loop {
        let mut guard = ring.readable_mut().await?;
        let rb = guard.get_inner_mut();
        let mut batch: Vec<SignalEvent> = Vec::new();
        while let Some(item) = rb.next() {
            let e: SignalEvent =
                unsafe { core::ptr::read_unaligned(item.as_ptr() as *const SignalEvent) };
            batch.push(e);
        }
        guard.clear_ready();

        if batch.is_empty() {
            continue;
        }

        let mut tx = db.begin().await?;
        for e in &batch {
            sqlx::query(
                "INSERT INTO signals (sig, sender_pid, sender_comm, target_pid, target_comm, alert) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
                .bind(e.sig)
                .bind(e.sender_pid)
                .bind(comm(&e.sender_comm))
                .bind(e.target_pid)
                .bind(comm(&e.target_comm))
                .bind(e.alert)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
    }
}

fn comm(b: &[u8; 16]) -> &str {
    let end = b.iter().position(|&c| c == 0).unwrap_or(16);
    core::str::from_utf8(&b[..end]).unwrap_or("?")
}

async fn store_procs(db: &SqlitePool, batch: &[ProcEvent]) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    for e in batch {
        match ProcKind::try_from(e.kind) {
            Ok(ProcKind::Fork) => {
                sqlx::query(
                    "INSERT INTO processes (pid, ppid, comm, start_ns) VALUES (?1, ?2, ?3, ?4)",
                )
                .bind(e.pid)
                .bind(e.ppid)
                .bind(comm(&e.comm))
                .bind(e.ts_ns as i64)
                .execute(&mut *tx)
                .await?;
            }
            Ok(ProcKind::Exec) => {
                sqlx::query(
                    "UPDATE processes SET comm = ?1, exe = ?2, cmdline = ?3
                     WHERE pid = ?4 AND end_ns IS NULL",
                )
                .bind(comm(&e.comm))
                .bind(cstr(&e.filename))
                .bind(cmdline(e.pid))
                .bind(e.pid)
                .execute(&mut *tx)
                .await?;
            }
            Ok(ProcKind::Exit) => {
                sqlx::query("UPDATE processes SET end_ns = ?1 WHERE pid = ?2 AND end_ns IS NULL")
                    .bind(e.ts_ns as i64)
                    .bind(e.pid)
                    .execute(&mut *tx)
                    .await?;
            }
            Err(_) => {}
        }
    }
    tx.commit().await
}

async fn close_stale(db: &SqlitePool) -> Result<(), sqlx::Error> {
    let open: Vec<(i64, i64)> =
        sqlx::query_as("SELECT id, pid FROM processes WHERE end_ns IS NULL")
            .fetch_all(db)
            .await?;
    let mut tx = db.begin().await?;
    for (id, pid) in open {
        if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
            sqlx::query("UPDATE processes SET end_ns = start_ns, lost=1 WHERE id=?1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await
}

fn cstr(b: &[u8]) -> &str {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..end]).unwrap_or("?")
}

fn cmdline(pid: u32) -> Option<String> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let text = String::from_utf8_lossy(&raw).replace('\0', " ");
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}
