use sqlx::SqlitePool;

use crate::models::ProcRow;

fn describe(p: &ProcRow) -> String {
    format!(
        "pid={} comm={} exe={} cmdline={}",
        p.pid,
        p.comm,
        p.exe.as_deref().unwrap_or("?"),
        p.cmdline.as_deref().unwrap_or("?"),
    )
}

pub(crate) async fn process_chain(db: &SqlitePool, id: i64) -> anyhow::Result<String> {
    let target: ProcRow = sqlx::query_as(
        "SELECT id, pid, ppid, comm, start_ns, end_ns, started_at, lost, exe, cmdline
           FROM processes WHERE id = ?1",
    )
    .bind(id)
    .fetch_one(db)
    .await?;

    let mut chain = format!("<process>\n{}", describe(&target));
    let (mut ppid, mut at) = (target.ppid, target.start_ns);
    for _ in 0..8 {
        let parent: Option<ProcRow> = sqlx::query_as(
            "SELECT id, pid, ppid, comm, start_ns, end_ns, started_at, lost, exe, cmdline
               FROM processes
              WHERE pid = ?1 AND start_ns <= ?2 AND (end_ns IS NULL OR end_ns >= ?2)
              ORDER BY start_ns DESC LIMIT 1",
        )
        .bind(ppid)
        .bind(at)
        .fetch_optional(db)
        .await?;
        let Some(p) = parent else { break };
        chain.push_str("\nstarted by: ");
        chain.push_str(&describe(&p));
        ppid = p.ppid;
        at = p.start_ns;
    }
    chain.push_str("\n</process>");

    Ok(chain)
}
