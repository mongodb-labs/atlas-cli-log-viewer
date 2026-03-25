mod helpers;
mod operations;

use std::fmt;
use std::io::Read;

use anyhow::{Context, Result};
use async_trait::async_trait;
use flate2::read::GzDecoder;
use mongodb_atlas_cli::atlas::client::AtlasClient;

use crate::log_entry::{self, MongoLogEntry};
use helpers::parse_hostnames_from_connection_string;
use operations::{
    DownloadGroupClusterLogOperation, DownloadGroupClusterLogOperationUrlParams,
    ListGroupClusterOperation, ListGroupClusterOperationUrlParams,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterInfo {
    pub name: String,
    pub hostnames: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogType {
    Mongodb,
    Mongos,
    MongodbAuditLog,
    MongosAuditLog,
}

impl fmt::Display for LogType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogType::Mongodb => write!(f, "mongodb"),
            LogType::Mongos => write!(f, "mongos"),
            LogType::MongodbAuditLog => write!(f, "mongodb-audit-log"),
            LogType::MongosAuditLog => write!(f, "mongos-audit-log"),
        }
    }
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AtlasApi: Send + Sync {
    async fn list_clusters(&self) -> Result<Vec<ClusterInfo>>;

    async fn download_cluster_log(
        &self,
        host_name: &str,
        log_type: LogType,
    ) -> Result<Vec<MongoLogEntry>>;
}

pub struct AtlasApiClient {
    client: AtlasClient,
    group_id: String,
}

impl AtlasApiClient {
    pub fn new(project_id: Option<String>) -> Result<Self> {
        let client = AtlasClient::from_defaults().context("failed to create Atlas client")?;
        let group_id = project_id
            .or_else(|| client.config().project_id.clone())
            .context(
            "no project_id: pass one explicitly or set project_id in the active Atlas CLI profile",
        )?;
        Ok(Self { client, group_id })
    }
}

#[async_trait]
impl AtlasApi for AtlasApiClient {
    async fn list_clusters(&self) -> Result<Vec<ClusterInfo>> {
        let op = ListGroupClusterOperation::builder()
            .url_parameters(
                ListGroupClusterOperationUrlParams::builder()
                    .group_id(self.group_id.clone())
                    .build(),
            )
            .build();

        let page = self
            .client
            .execute(op)
            .await
            .context("failed to list clusters")?;

        let clusters = page
            .results
            .into_iter()
            .map(|c| {
                let hostnames = c
                    .connection_strings
                    .and_then(|cs| cs.standard)
                    .map(|s| parse_hostnames_from_connection_string(&s))
                    .unwrap_or_default();
                ClusterInfo {
                    name: c.name,
                    hostnames,
                }
            })
            .collect();

        Ok(clusters)
    }

    async fn download_cluster_log(
        &self,
        host_name: &str,
        log_type: LogType,
    ) -> Result<Vec<MongoLogEntry>> {
        let op = DownloadGroupClusterLogOperation::builder()
            .url_parameters(
                DownloadGroupClusterLogOperationUrlParams::builder()
                    .group_id(self.group_id.clone())
                    .host_name(host_name.to_string())
                    .log_name(log_type.to_string())
                    .build(),
            )
            .build();

        let gz_bytes = self
            .client
            .execute(op)
            .await
            .context("failed to download cluster log")?;

        let mut content = String::new();
        GzDecoder::new(gz_bytes.as_ref())
            .read_to_string(&mut content)
            .context("failed to decompress cluster log")?;

        let entries = content
            .lines()
            .filter_map(log_entry::parse_log_line)
            .collect();

        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_type_displays_correctly() {
        assert_eq!(LogType::Mongodb.to_string(), "mongodb");
        assert_eq!(LogType::Mongos.to_string(), "mongos");
        assert_eq!(LogType::MongodbAuditLog.to_string(), "mongodb-audit-log");
        assert_eq!(LogType::MongosAuditLog.to_string(), "mongos-audit-log");
    }
}
