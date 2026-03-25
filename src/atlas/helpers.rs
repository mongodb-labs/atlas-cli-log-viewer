/// Extracts individual hostnames from a `mongodb://` connection string.
///
/// Atlas `standard` connection strings look like:
/// `mongodb://host1:27017,host2:27017,host3:27017/?ssl=true&replicaSet=rs0`
pub(crate) fn parse_hostnames_from_connection_string(connection_string: &str) -> Vec<String> {
    let without_scheme = connection_string
        .strip_prefix("mongodb://")
        .or_else(|| connection_string.strip_prefix("mongodb+srv://"))
        .unwrap_or(connection_string);

    // Strip credentials if present (user:pass@hosts)
    let after_auth = without_scheme
        .rsplit_once('@')
        .map(|(_, hosts)| hosts)
        .unwrap_or(without_scheme);

    let hosts_part = after_auth.split('/').next().unwrap_or("");

    hosts_part
        .split(',')
        .filter_map(|host_port| {
            let host = host_port.split(':').next().unwrap_or("").trim();
            if host.is_empty() {
                None
            } else {
                Some(host.to_string())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hostnames_extracts_hosts_from_standard_connection_string() {
        let cs = "mongodb://host1.example.com:27017,host2.example.com:27017,host3.example.com:27017/?ssl=true&replicaSet=rs0";
        let hosts = parse_hostnames_from_connection_string(cs);
        assert_eq!(
            hosts,
            vec![
                "host1.example.com",
                "host2.example.com",
                "host3.example.com"
            ]
        );
    }

    #[test]
    fn parse_hostnames_handles_srv_scheme() {
        let cs = "mongodb+srv://cluster0.abc123.mongodb.net";
        let hosts = parse_hostnames_from_connection_string(cs);
        assert_eq!(hosts, vec!["cluster0.abc123.mongodb.net"]);
    }

    #[test]
    fn parse_hostnames_strips_credentials() {
        let cs = "mongodb://user:p%40ss@host1.example.com:27017,host2.example.com:27017/mydb";
        let hosts = parse_hostnames_from_connection_string(cs);
        assert_eq!(hosts, vec!["host1.example.com", "host2.example.com"]);
    }

    #[test]
    fn parse_hostnames_returns_empty_for_empty_string() {
        let hosts = parse_hostnames_from_connection_string("");
        assert!(hosts.is_empty());
    }
}
