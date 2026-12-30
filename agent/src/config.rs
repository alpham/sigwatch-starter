use std::path::PathBuf;

use clap::Parser;
use serde::Deserialize;

const DEFAULT_PATH: &str = "/etc/bpf-agent/agent.toml";

#[derive(Parser)]
#[command(about = "eBPF agent for bpf-agent")]
struct Args {
    /// Path to the config file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    pub storage: Storage,
    pub probes: Probes,
    pub rules: Rules,
    pub sdk_listener: SdkListener,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Storage {
    pub db_path: PathBuf,
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            db_path: "/var/lib/bpf-agent/signals.db".into(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Probes {
    pub signals: bool,
    pub processes: bool,
}

impl Default for Probes {
    fn default() -> Self {
        Self {
            signals: true,
            processes: true,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rules {
    pub protected: Vec<String>,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SdkListener {
    pub socket_path: PathBuf,
}

impl Default for SdkListener {
    fn default() -> Self {
        Self {
            socket_path: "/var/lib/bpf-agent/agent.sock".into(),
        }
    }
}

pub(crate) fn load() -> anyhow::Result<Config> {
    let args = Args::parse();
    let (path, required) = match args.config {
        Some(p) => (p, true),
        None => (PathBuf::from(DEFAULT_PATH), false),
    };

    if !required && !path.exists() {
        println!("no config at {}, using defaults", path.display());
        return Ok(Config::default());
    }

    let text = std::fs::read_to_string(&path)
        .map_err(|e| anyhow::anyhow!("cannot read config {}: {e}", path.display()))?;
    let cfg =
        toml::from_str(&text).map_err(|e| anyhow::anyhow!("bad config {}: {e}", path.display()))?;
    Ok(cfg)
}
