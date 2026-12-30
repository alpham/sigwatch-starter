use crate::linker::{KEEP, SharedLinks};
use std::path::Path;

use protocol::SdkMsg;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    net::{UnixListener, UnixStream},
};

const MAX_LINE: u64 = 16 * 1024;

pub(crate) fn bind(path: &Path) -> anyhow::Result<UnixListener> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => anyhow::bail!("cannot remove old socket {}: {e}", path.display()),
    }
    UnixListener::bind(path)
        .map_err(|e| anyhow::anyhow!("cannot listen on {}: {e}", path.display()))
}

pub(crate) async fn serve(listener: UnixListener, links: SharedLinks) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let links = links.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle(stream, links).await {
                        eprintln!("[sdk] connection dropped: {e}");
                    }
                });
            }
            Err(e) => eprintln!("[sdk] accept failed: {e}"),
        }
    }
}

async fn handle(stream: UnixStream, links: SharedLinks) -> anyhow::Result<()> {
    let cred = stream.peer_cred()?;
    let Some(pid) = cred.pid() else {
        anyhow::bail!("peer has no pid");
    };
    println!("[sdk] connected: pid={pid} uid={}", cred.uid());

    let conn = links.lock().unwrap().connect(pid as u32);
    let result = read_messages(stream, pid, conn, &links).await;
    println!("[sdk] disconnected: pid={pid}");

    tokio::time::sleep(KEEP).await;
    links.lock().unwrap().disconnect(conn);
    result
}

async fn read_messages(
    stream: UnixStream,
    pid: i32,
    conn: u64,
    links: &SharedLinks,
) -> anyhow::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();

    loop {
        line.clear();
        let n = (&mut reader).take(MAX_LINE).read_line(&mut line).await?;
        if n == 0 {
            return Ok(());
        }

        if !line.ends_with('\n') && n as u64 >= MAX_LINE {
            anyhow::bail!("line over {MAX_LINE} bytes from pid {pid}");
        }

        match serde_json::from_str::<SdkMsg>(&line) {
            Ok(msg) => links.lock().unwrap().message(conn, msg),
            Err(e) => eprintln!("[sdk] bad message from pid {pid}: {e}"),
        }
    }
}
