use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub const ATTR_SUMMARY_LENGTH: usize = 20;
pub const TAGS_SUMMARY_LENGTH: usize = 15;
pub const TRUNCATED_SUMMARY_LENGTH: usize = 10;
pub const SIZE_SUMMARY_LENGTH: usize = 10;

fn deserialize_optional_json_as_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<Value> = Option::deserialize(deserializer)?;
    Ok(value.map(|v| v.to_string()))
}

fn deserialize_mongo_timestamp<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Value = Value::deserialize(deserializer)?;
    // Extract the timestamp from {"$date":"2025-11-26T14:51:25.679+00:00"}
    value
        .get("$date")
        .and_then(|v| v.as_str())
        .map(String::from)
        .ok_or_else(|| serde::de::Error::custom("Missing $date field in timestamp"))
}

/// - `t`: Timestamp (as ISO 8601 string)
/// - `s`: Severity (I/W/E for Info/Warning/Error)
/// - `c`: Component (e.g., NETWORK, CONTROL)
/// - `id`: Numeric log ID
/// - `ctx`: Context (e.g., connection ID)
/// - `msg`: Human-readable message
/// - Optional fields: `svc`, `attr`, `tags`, `truncated`, `size`
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MongoLogEntry {
    #[serde(deserialize_with = "deserialize_mongo_timestamp")]
    pub t: String,
    pub s: String,
    pub c: String,
    pub id: i64,
    pub ctx: String,
    #[serde(default)]
    pub svc: String,
    pub msg: String,
    #[serde(default, deserialize_with = "deserialize_optional_json_as_string")]
    pub attr: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_json_as_string")]
    pub truncated: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_json_as_string")]
    pub size: Option<String>,
    #[serde(skip)]
    pub raw: String,
}

impl MongoLogEntry {
    fn pretty_print_json(json_str: &str) -> String {
        // Try to parse and pretty print the JSON
        if let Ok(value) = serde_json::from_str::<Value>(json_str) {
            if let Ok(pretty) = serde_json::to_string_pretty(&value) {
                return pretty;
            }
        }
        // If parsing fails, return original
        json_str.to_string()
    }

    #[must_use]
    pub fn get_timestamp(&self) -> String {
        // Extract just the time portion (HH:MM:SS) from ISO 8601 timestamp string
        self.t
            .split('T')
            .nth(1)
            .and_then(|time_part| time_part.split('.').next())
            .map_or_else(|| self.t.clone(), ToString::to_string)
    }

    #[must_use]
    pub fn get_attr_summary(&self) -> String {
        truncate_optional(self.attr.as_ref(), ATTR_SUMMARY_LENGTH)
    }

    #[must_use]
    pub fn get_tags_summary(&self) -> String {
        self.tags
            .as_ref()
            .map(|t| truncate_with_ellipsis(&format!("{t:?}"), TAGS_SUMMARY_LENGTH))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn get_truncated_summary(&self) -> String {
        truncate_optional(self.truncated.as_ref(), TRUNCATED_SUMMARY_LENGTH)
    }

    #[must_use]
    pub fn get_size_summary(&self) -> String {
        truncate_optional(self.size.as_ref(), SIZE_SUMMARY_LENGTH)
    }

    #[must_use]
    pub fn as_fields(&self) -> Vec<(String, String)> {
        let mut fields = vec![
            ("t".to_string(), self.t.clone()),
            ("s".to_string(), self.s.clone()),
            ("c".to_string(), self.c.clone()),
            ("id".to_string(), self.id.to_string()),
            ("ctx".to_string(), self.ctx.clone()),
        ];

        if !self.svc.is_empty() {
            fields.push(("svc".to_string(), self.svc.clone()));
        }

        fields.push(("msg".to_string(), self.msg.clone()));

        if let Some(attr) = &self.attr {
            fields.push(("attr".to_string(), Self::pretty_print_json(attr)));
        }

        if let Some(tags) = &self.tags {
            fields.push(("tags".to_string(), format!("{tags:?}")));
        }

        if let Some(truncated) = &self.truncated {
            fields.push(("truncated".to_string(), Self::pretty_print_json(truncated)));
        }

        if let Some(size) = &self.size {
            fields.push(("size".to_string(), Self::pretty_print_json(size)));
        }

        fields
    }
}

#[must_use]
pub fn parse_log_line(line: &str) -> Option<MongoLogEntry> {
    serde_json::from_str(line)
        .ok()
        .map(|mut entry: MongoLogEntry| {
            entry.raw = line.to_string();
            entry
        })
}

fn truncate_with_ellipsis(s: &str, max_len: usize) -> String {
    let char_count = s.chars().count();
    if char_count > max_len {
        let truncate_at = max_len.saturating_sub(3); // Reserve 3 chars for "..."
        let truncated: String = s.chars().take(truncate_at).collect();
        format!("{truncated}...")
    } else {
        s.to_string()
    }
}

fn truncate_optional(opt: Option<&String>, max_len: usize) -> String {
    opt.map(|s| truncate_with_ellipsis(s, max_len))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mongo_log() {
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","svc":"mongod","msg":"Connection accepted","attr":{"remote":"192.168.1.100:54321","connectionId":42}}"#;

        let entry = parse_log_line(line).expect("Failed to parse");

        assert_eq!(entry.s, "I");
        assert_eq!(entry.c, "NETWORK");
        assert_eq!(entry.id, 12345);
        assert_eq!(entry.ctx, "conn123");
        assert_eq!(entry.svc, "mongod");
        assert_eq!(entry.msg, "Connection accepted");

        let attr = entry.attr.expect("attr should be present");
        assert!(attr.contains("192.168.1.100"));
        assert!(attr.contains("connectionId"));
    }

    #[test]
    fn test_parse_with_truncated_and_size() {
        let line = r#"{"t":{"$date":"2024-01-15T10:30:47.789Z"},"s":"E","c":"QUERY","id":11111,"ctx":"conn456","msg":"Query failed","attr":{"error":"timeout"},"truncated":{"omitted":1024},"size":{"original":2048}}"#;

        let entry = parse_log_line(line).expect("Failed to parse");

        assert_eq!(entry.s, "E");
        assert_eq!(entry.msg, "Query failed");

        let truncated = entry.truncated.expect("truncated should be present");
        assert!(truncated.contains("omitted"));

        let size = entry.size.expect("size should be present");
        assert!(size.contains("original"));
    }
}
