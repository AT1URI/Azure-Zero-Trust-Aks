use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub port: u16,
    pub secrets_dir: PathBuf,
    pub required_secret_file: Option<String>,
    pub max_workloads: usize,
    pub shutdown_drain_ms: u64,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let secrets_dir = env::var("SECRETS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/mnt/secrets-store"));

        let required_secret_file = env::var("REQUIRED_SECRET_FILE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let max_workloads = env::var("MAX_WORKLOADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&v| v > 0 && v <= 10_000)
            .unwrap_or(1_000);

        let shutdown_drain_ms = env::var("SHUTDOWN_DRAIN_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1_500);

        Self {
            port,
            secrets_dir,
            required_secret_file,
            max_workloads,
            shutdown_drain_ms,
        }
    }
}
