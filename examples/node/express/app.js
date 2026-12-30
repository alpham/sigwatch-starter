import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as sleep } from "node:timers/promises";

import { bpfAgent } from "bpf-agent-sdk";
import express from "express";

const app = express();
app.use(bpfAgent());

async function run(command) {
  const child = spawn("sh", ["-c", command], { stdio: "ignore" });
  await once(child, "exit");
}

app.get("/", (req, res) => {
  res.json({ ok: true });
});

app.get("/slow", async (req, res) => {
  await sleep(3000);
  res.json({ ok: true });
});

app.get("/shell", async (req, res) => {
  await run("id");
  res.json({ ok: true });
});

app.get("/shell-late", async (req, res) => {
  await run("(sleep 2; id) &");
  res.json({ ok: true });
});

app.listen(8124, "127.0.0.1", () => console.log("listening on http://127.0.0.1:8124"));
