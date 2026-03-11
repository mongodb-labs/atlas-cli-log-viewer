use crate::logviewer::loader::extract_file;
use anyhow::Context;
use std::path::Path;

// public string that is the path to download logs to
pub const LOG_DOWNLOAD_PATH: &str = "./logs";

pub fn get_clusters() -> Vec<&'static str> {
    // Placeholder: return mock cluster names
    // TODO: Implement actual cluster fetching logic
    vec!["mock-cluster-1", "mock-cluster-2"]
}

pub fn get_cluster_log(_cluster_name: &str) -> anyhow::Result<String> {
    // _cluster_name currently unused, leaving as this will be needed once api call is implemented
    // Placeholder: return mock decompressed log content
    // TODO: Implement actual cluster log fetching logic which would download logs to LOG_DOWNLOAD_PATH
    let path = Path::new(LOG_DOWNLOAD_PATH).join("LOGFILE.log.gz");
    extract_file(&path).context("Failed to extract log file")
}

// TODO: Add tests for this module when api call is implemented
