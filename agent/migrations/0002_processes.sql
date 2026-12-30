CREATE TABLE processes (
    id         INTEGER PRIMARY KEY,
    pid        INTEGER NOT NULL,
    ppid       INTEGER NOT NULL,
    comm       TEXT NOT NULL,
    start_ns   INTEGER NOT NULL,
    end_ns     INTEGER,
    started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now'))
);

CREATE INDEX processes_pid ON processes (pid, end_ns);
