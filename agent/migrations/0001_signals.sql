CREATE TABLE signals (
  id            INTEGER PRIMARY KEY,
  ts            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
  sig           INTEGER NOT NULL,
  sender_pid    INTEGER NOT NULL,
  sender_comm   TEXT NOT NULL,
  target_pid    INTEGER NOT NULL,
  target_comm   TEXT NOT NULL
);
