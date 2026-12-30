use std::{path::PathBuf, time::Duration};

use protocol::SdkMsg;
use tokio::{io::AsyncWriteExt, net::UnixStream, sync::mpsc, time::sleep};

const BATCH: usize = 64;
const RETRY: Duration = Duration::from_secs(1);

pub(crate) async fn run(path: PathBuf, mut rx: mpsc::Receiver<SdkMsg>) {
    let mut batch = Vec::with_capacity(BATCH);
    let mut buf = Vec::new();

    while !rx.is_closed() {
        let Ok(mut stream) = UnixStream::connect(&path).await else {
            sleep(RETRY).await;
            continue;
        };

        loop {
            if rx.recv_many(&mut batch, BATCH).await == 0 {
                return;
            }
            buf.clear();
            for msg in batch.drain(..) {
                if serde_json::to_writer(&mut buf, &msg).is_ok() {
                    buf.push(b'\n');
                }
            }
            if stream.write_all(&buf).await.is_err() {
                break;
            }
        }
    }
}
