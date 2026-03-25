use mongodb_atlas_cli::atlas::operation;
use serde::Deserialize;

#[derive(Debug)]
#[operation(method = GET, version = "2024-08-05")]
#[url("/api/atlas/v2/groups/{group_id}/clusters")]
#[response(paginated, ClusterResponse)]
pub(crate) struct ListGroupClusterRequest {}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterResponse {
    pub(crate) name: String,
    pub(crate) connection_strings: Option<ConnectionStringsResponse>,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionStringsResponse {
    pub(crate) standard: Option<String>,
}

#[derive(Debug)]
#[operation(method = GET, version = "2023-02-01")]
#[url("/api/atlas/v2/groups/{group_id}/clusters/{host_name}/logs/{log_name}.gz")]
#[response(gzip)]
pub(crate) struct DownloadGroupClusterLogRequest {}
