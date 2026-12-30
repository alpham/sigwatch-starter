CREATE TABLE links (
  id        INTEGER PRIMARY KEY,
  ts        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
  app_pid   INTEGER NOT NULL,
  app       TEXT NOT NULL,
  pid       INTEGER NOT NULL,
  cmdline   TEXT NOT NULL,
  suspects  TEXT NOT NULL
);
