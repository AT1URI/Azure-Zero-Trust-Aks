use crate::config::AppConfig;
use crate::metrics::AppMetrics;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use tokio::sync::RwLock;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkloadRecord {
    pub id: String,
    pub name: String,
    pub namespace: String,
    pub image_digest: String,
    pub run_as_user: u32,
    pub cosign_verified: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SecretMountStatus {
    Verified { bytes: usize },
    NotConfigured,
    MissingOrEmpty(String),
}

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub metrics: AppMetrics,
    pub started_at: Instant,
    draining: Arc<AtomicBool>,
    pub workloads: Arc<RwLock<HashMap<String, WorkloadRecord>>>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            metrics: AppMetrics::new(),
            started_at: Instant::now(),
            draining: Arc::new(AtomicBool::new(false)),
            workloads: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn is_draining(&self) -> bool {
        self.draining.load(Ordering::SeqCst)
    }

    pub fn start_draining(&self) {
        self.draining.store(true, Ordering::SeqCst);
        self.metrics.service_draining.set(1);
    }

    pub fn check_secret_mount(&self) -> SecretMountStatus {
        let Some(ref file_name) = self.config.required_secret_file else {
            return SecretMountStatus::NotConfigured;
        };

        let target = self.config.secrets_dir.join(file_name);
        match fs::read_to_string(&target) {
            Ok(content) if !content.trim().is_empty() => SecretMountStatus::Verified {
                bytes: content.len(),
            },
            Ok(_) => SecretMountStatus::MissingOrEmpty(format!(
                "secret file {} is empty",
                target.display()
            )),
            Err(err) => SecretMountStatus::MissingOrEmpty(format!(
                "unable to read {}: {}",
                target.display(),
                err
            )),
        }
    }
}
