# bpf-agent

A small Linux security monitor written in Rust with eBPF. It watches signals and processes from the
kernel, and when a web application starts a program, it works out **which HTTP request was
responsible**.

> **This is an educational project.** It exists to learn eBPF, Rust, security and performance by
> building something real. It has not been audited or hardened, so do not use it to protect
> production systems.

## What it does

- **Records signals and processes.** eBPF programs report every signal, fork, exec and exit, and the
  agent stores them in SQLite.
- **Raises alerts.** A `SIGKILL` sent to a process on the protected list is marked as an alert.
- **Links programs to HTTP requests.** A web app adds one line of middleware. If the app then starts
  a shell, the agent lists the requests that were in flight at that moment.
- **Explains processes with AI (optional).** From the web page you can ask Claude Haiku to explain a
  process, and Jev for a verdict, from `dont_kill` to `kill_immediately`.

It only observes and reports. Nothing is blocked or killed.

## How it works

```mermaid
flowchart LR
    subgraph user["User space"]
        app["Web app + SDK"]
        agent["bpf-agent<br/>(root)"]
        db[("SQLite")]
        web["Web UI<br/>(not root)"]
    end
    subgraph kernel["Linux kernel"]
        ebpf["eBPF programs"]
    end

    app -- "request start / end<br/>(Unix socket)" --> agent
    ebpf -- "signals, fork, exec, exit<br/>(ring buffers)" --> agent
    agent -- writes --> db
    db -- "read-only" --> web
```

The SDK stamps each request with the same clock the kernel uses. When the app forks, the agent looks
for the requests whose start and end surround that moment:

| Result | Meaning |
| --- | --- |
| `one suspect` | Exactly one request was in flight |
| `ambiguous` | Several requests were in flight, and all of them are listed |
| `no request in flight` | The program was not started during a request |

| Folder | Contents |
| --- | --- |
| `ebpf/` | eBPF programs that run in the kernel |
| `agent/` | Loads the eBPF programs, links events to requests, writes to SQLite. Runs as root |
| `common/` | Types shared by `ebpf` and `agent` |
| `protocol/` | Messages between the SDK and the agent |
| `web/` | Web server and page. Runs as a normal user |
| `sdk/core/` | The SDK itself, in Rust |
| `sdk/python/`, `sdk/node/`, `sdk/go/` | Thin bindings over the core (`sdk/c/` is the C interface Go uses) |
| `examples/` | A small app for FastAPI, Express and Go `net/http` |

## Requirements

- **Linux with kernel 6.16 or newer.** The agent reads a field (`group_dead`) that older kernels do
  not have. Ubuntu 24.04 ships with an older kernel. Use Ubuntu 26.04.
- `x86_64` or `aarch64`.
- Root access, to load eBPF programs.

macOS and Windows cannot run it directly, so use a Linux VM. A VM is also a good idea on Linux,
because the agent runs as root.

## 1. Create a Linux VM

This example uses [Lima](https://lima-vm.io) 2.0 or newer on macOS. If you already have a suitable
Linux machine, go to step 2.

On your **Mac**:

```shell
brew install lima
git clone <repository-url> bpf-agent
cd bpf-agent

limactl start --name=bpf --cpus=4 --memory=8 --disk=40 \
  --containerd=none --mount-only "$PWD:w" template:ubuntu-26.04
```

`--mount-only "$PWD:w"` shares only this folder with the VM, and makes it writable. The rest of your
home folder stays out of reach.

Open a shell in the VM, from the same folder:

```shell
limactl shell bpf
```

Lima keeps the same path inside the VM, so you are already in the project. Run `limactl shell bpf`
again for every extra terminal you need.

**Every command from here on runs inside the VM, from the project root.**

## 2. Prepare the VM

Check the kernel. The second command must print a line containing `group_dead`:

```shell
uname -r
sudo grep group_dead /sys/kernel/tracing/events/sched/sched_process_exit/format
```

Install the system packages:

```shell
sudo apt update
sudo apt install -y build-essential ca-certificates curl git pkg-config python3-venv nodejs npm golang-go
```

Python, Node and Go are only needed for their own example, so leave out what you will not use. The
examples need Python 3.11, Node 18 and Go 1.24, or newer.

Install Rust. The eBPF programs need the nightly toolchain and `bpf-linker`:

```shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
rustup toolchain install nightly --component rust-src
cargo install bpf-linker
```

Keep build output on the VM's own disk, which is faster than the shared folder:

```shell
echo 'export CARGO_TARGET_DIR=$HOME/bpf-agent-target' >> ~/.bashrc
export CARGO_TARGET_DIR=$HOME/bpf-agent-target
```

Create the data folder. The agent writes here as root, and your user's group can read it:

```shell
sudo install -d -o root -g "$(id -gn)" -m 2770 /var/lib/bpf-agent
```

## 3. Configure

```shell
cp agent/config.example.toml agent/config.toml
cp web/config.example.toml web/config.toml
```

The defaults work as they are. `config.toml` files are ignored by git.

The AI buttons need keys in `web/config.toml`: an Anthropic API key under `[anthropic]`, and a
TypeSafe key under `[jev]`. Everything else works without them. Pressing a button sends that
process's name, path and command line, and those of its parents, to the provider. Command lines can
contain secrets.

## 4. Run the agent and the web page

Terminal 1, the agent. Start it first, because it creates the database:

```shell
RUST_LOG=info cargo run --release \
  --config 'target."cfg(all())".runner="sudo --preserve-env=RUST_LOG"' \
  -- -c agent/config.toml
```

Cargo builds as your user, and only the finished program runs with `sudo`.

Terminal 2, the web page, without `sudo`:

```shell
cargo build --release -p web
$CARGO_TARGET_DIR/release/web -c web/config.toml
```

Open <http://127.0.0.1:8765> in the browser on your Mac. Lima forwards the port.

> The page has no login. The example config listens on `0.0.0.0`, so on a machine that others can
> reach, change `listen` to `127.0.0.1:8765`.

To see an alert, kill a protected process (`sleep` is on the list in the example config), then look
at the **Signals** tab:

```shell
sleep 100 &
kill -9 $!
```

## 5. Run an example app

Pick one, or run all three in separate terminals.

**Python (FastAPI), port 8123**

```shell
python3 -m venv ~/sdk-venv
. ~/sdk-venv/bin/activate
pip install maturin fastapi uvicorn
(cd sdk/python && maturin develop --release)

cd examples/python/fastapi
uvicorn app:app --port 8123 --no-proxy-headers
```

`--no-proxy-headers` matters. Without it, a client can use `X-Forwarded-For` to report a false
address.

**Node (Express), port 8124**

```shell
(cd sdk/node && npm run build)
cd examples/node/express
npm install
node app.js
```

**Go (net/http), port 8125**

```shell
sh sdk/go/build.sh
cd examples/go/nethttp
go run .
```

After changing the Rust code, rebuild the SDK and use `go run -a .`, because Go does not notice that
the library changed.

The agent prints `[sdk] connected` for each app that starts.

## 6. Try it

Use the port of the app you started:

```shell
port=8123

# One request starts a shell
curl 127.0.0.1:$port/shell

# Two requests are in flight when the shell starts
curl 127.0.0.1:$port/slow & sleep 1; curl 127.0.0.1:$port/shell; wait

# The program outlives the request that started it
curl 127.0.0.1:$port/shell-late
```

Open the **Links** tab. The newest entries are at the top:

| Request | Programs | Result |
| --- | --- | --- |
| `/shell` | `sh`, `id` | `one suspect` |
| `/slow` and `/shell` together | `sh`, `id` | `ambiguous (2)` |
| `/shell-late` | `sh`, `sleep`, and `id` two seconds later | `one suspect` |

These endpoints run fixed commands. They imitate what happens after a break-in and are not
vulnerable themselves.

## Add it to your own app

```python
app.add_middleware(BpfAgentMiddleware)                      # FastAPI or Starlette
```

```js
app.use(bpfAgent());                                        // Express
```

```go
http.ListenAndServe(addr, bpfagent.Middleware(mux))         // Go net/http
```

The app never waits for the agent. If the agent is down, requests are served as usual and are simply
not reported.

## Tests

The runner setting avoids `sudo`, which these tests do not need:

```shell
cargo test -p sdk-core -p agent --config 'target."cfg(all())".runner="env"'
```

## Troubleshooting

| Problem | What to check |
| --- | --- |
| Processes never show as finished | The kernel is older than 6.16. Run the `group_dead` check in step 2 |
| The agent build cannot find `bpf-linker` | Run `. "$HOME/.cargo/env"`, then `cargo install bpf-linker` |
| The web server cannot open the database | Start the agent first, and check the owner and mode of `/var/lib/bpf-agent` |
| The agent never prints `[sdk] connected` | The SDK fails silently. Run the app as the user whose group owns `/var/lib/bpf-agent` |
| `missing field` errors from `[sdk]` | The SDK is older than the agent. Rebuild the SDK and restart the app |
| `Cannot find module './native.node'` | Run `npm run build` in `sdk/node`, then `npm install` in the example |

## Known limits

- With many requests in flight, every one of them is a suspect. Timing alone cannot separate them.
- `one suspect` is not proof. A background job in the app may have started the program.
- In Node, a request counts as finished when its connection closes, even if the handler is still
  running. A client that disconnects early can avoid being linked.
- Behind a reverse proxy, the reported address is the proxy's.
- After the agent restarts, the first request from each running app may not be linked.

## Clean up

On your Mac:

```shell
limactl stop bpf
limactl delete bpf    # deletes the VM and everything in it, but not the shared project folder
```

## License

With the exception of eBPF code, bpf-agent is distributed under the terms
of either the [MIT license] or the [Apache License] (version 2.0), at your
option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this crate by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.

### eBPF

All eBPF code is distributed under either the terms of the
[GNU General Public License, Version 2] or the [MIT license], at your
option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the GPL-2 license, shall be
dual licensed as above, without any additional terms or conditions.

[Apache license]: LICENSE-APACHE
[MIT license]: LICENSE-MIT
[GNU General Public License, Version 2]: LICENSE-GPL2
