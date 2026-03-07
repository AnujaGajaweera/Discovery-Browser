//! Download manager.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A download entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub destination: PathBuf,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub status: DownloadStatus,
    pub started_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    InProgress,
    Paused,
    Complete,
    Failed,
    Cancelled,
}

/// Manages active and completed downloads.
pub struct DownloadManager {
    downloads: Vec<Download>,
    download_dir: PathBuf,
    next_id: u64,
}

impl DownloadManager {
    pub fn new(download_dir: PathBuf) -> Self {
        Self {
            downloads: Vec::new(),
            download_dir,
            next_id: 1,
        }
    }

    pub fn start_download(&mut self, url: &str, filename: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        let download = Download {
            id,
            url: url.into(),
            filename: filename.into(),
            destination: self.download_dir.join(filename),
            total_bytes: None,
            downloaded_bytes: 0,
            status: DownloadStatus::InProgress,
            started_at: chrono::Utc::now().timestamp(),
        };

        tracing::info!("Download started: {} → {}", url, filename);
        self.downloads.push(download);
        id
    }

    pub fn cancel_download(&mut self, id: u64) {
        if let Some(dl) = self.downloads.iter_mut().find(|d| d.id == id) {
            dl.status = DownloadStatus::Cancelled;
        }
    }

    pub fn active_downloads(&self) -> Vec<&Download> {
        self.downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::InProgress)
            .collect()
    }

    pub fn all_downloads(&self) -> &[Download] {
        &self.downloads
    }
}
