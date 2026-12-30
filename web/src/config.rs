use clap::Parser;
use serde::Deserialize;
use std::path::PathBuf;

const DEFAULT_PATH: &str = "/etc/bpf-agent/config.toml";

#[derive(Parser)]
#[command(about = "Web UI for bpf-agent")]
struct Args {
    /// Path to the config file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub web: Web,
    pub anthropic: Anthropic,
    pub jev: Jev,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub listen: String,
    pub db_path: String,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:8765".into(),
            db_path: "/var/lib/bpf-agent/signals.db".into(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Anthropic {
    pub api_key: String,
    pub api_version: String,
    pub max_tokens: u32,
    pub model: String,
}

impl Default for Anthropic {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            api_version: "2023-06-01".into(),
            max_tokens: 500,
            model: "claude-haiku-5-5".into(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Jev {
    pub api_key: String,
    pub url: String,
    pub model: String,
}

impl Default for Jev {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            url: "https://api.typesafe.ai/v1/systemone".into(),
            model: "jev-latest".into(),
        }
    }
}

pub fn load() -> anyhow::Result<Config> {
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
