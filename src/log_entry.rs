use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub const TAGS_SUMMARY_LENGTH: usize = 15;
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
    pub fn get_attr_summary_with_max_len(&self, max_len: usize) -> String {
        truncate_optional(self.attr.as_deref(), max_len)
    }

    #[must_use]
    pub fn get_msg_summary_with_max_len(&self, max_len: usize) -> String {
        truncate_optional(Some(&self.msg), max_len)
    }

    #[must_use]
    pub fn get_tags_summary(&self) -> String {
        let s = self.tags.as_ref().map(|t| format!("{t:?}"));
        truncate_optional(s.as_deref(), TAGS_SUMMARY_LENGTH)
    }

    #[must_use]
    pub fn get_truncated_summary_with_max_len(&self, max_len: usize) -> String {
        truncate_optional(self.truncated.as_deref(), max_len)
    }

    #[must_use]
    pub fn get_size_summary(&self) -> String {
        truncate_optional(self.size.as_deref(), SIZE_SUMMARY_LENGTH)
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

        let push_opt_json =
            |fields: &mut Vec<(String, String)>, name: &str, value: Option<&String>| {
                if let Some(s) = value {
                    fields.push((name.to_string(), Self::pretty_print_json(s)));
                }
            };

        push_opt_json(&mut fields, "attr", self.attr.as_ref());

        if let Some(tags) = &self.tags {
            fields.push(("tags".to_string(), format!("{tags:?}")));
        }

        push_opt_json(&mut fields, "truncated", self.truncated.as_ref());
        push_opt_json(&mut fields, "size", self.size.as_ref());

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
    const ELLIPSIS: &str = "…";
    let char_count = s.chars().count();
    if char_count > max_len {
        let truncate_at = max_len.saturating_sub(ELLIPSIS.chars().count()); // Reserve space for "…"
        let truncated: String = s.chars().take(truncate_at).collect();
        format!("{truncated}{ELLIPSIS}")
    } else {
        s.to_string()
    }
}

/// Truncates the string with "…" when over max_len; returns default for None.
fn truncate_optional(opt: Option<&str>, max_len: usize) -> String {
    opt.map(|s| truncate_with_ellipsis(s, max_len))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    #[test]
    fn test_parse_mongo_log() -> anyhow::Result<()> {
        // Arrange
        // 203.0.113.0/24 is TEST-NET (RFC 5737), reserved for documentation/examples
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","svc":"mongod","msg":"Connection accepted","attr":{"remote":"203.0.113.1:54321","connectionId":42}}"#;

        // Act
        let entry = parse_log_line(line).ok_or_else(|| anyhow!("Failed to parse"))?;

        // Assert
        assert_eq!(entry.s, "I");
        assert_eq!(entry.c, "NETWORK");
        assert_eq!(entry.id, 12345);
        assert_eq!(entry.ctx, "conn123");
        assert_eq!(entry.svc, "mongod");
        assert_eq!(entry.msg, "Connection accepted");

        let attr = entry
            .attr
            .ok_or_else(|| anyhow!("attr should be present"))?;
        assert!(attr.contains("203.0.113.1"));
        assert!(attr.contains("connectionId"));
        Ok(())
    }

    #[test]
    fn test_parse_with_truncated_and_size() -> anyhow::Result<()> {
        // Arrange
        let line = r#"{"t":{"$date":"2024-01-15T10:30:47.789Z"},"s":"E","c":"QUERY","id":11111,"ctx":"conn456","msg":"Query failed","attr":{"error":"timeout"},"truncated":{"omitted":1024},"size":{"original":2048}}"#;

        // Act
        let entry = parse_log_line(line).ok_or_else(|| anyhow!("Failed to parse"))?;

        // Assert
        assert_eq!(entry.s, "E");
        assert_eq!(entry.msg, "Query failed");

        let truncated = entry
            .truncated
            .ok_or_else(|| anyhow!("truncated should be present"))?;
        assert!(truncated.contains("omitted"));

        let size = entry
            .size
            .ok_or_else(|| anyhow!("size should be present"))?;
        assert!(size.contains("original"));
        Ok(())
    }

    #[test]
    fn parse_log_line_returns_none_for_invalid_json() {
        // Arrange & Act & Assert
        assert!(parse_log_line("not json").is_none());
        assert!(parse_log_line("").is_none());
        assert!(parse_log_line(r#"{"incomplete":"#).is_none());
    }

    #[test]
    fn get_timestamp_extracts_time_portion() -> anyhow::Result<()> {
        // Arrange
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":1,"ctx":"","msg":"x"}"#;

        // Act
        let entry = parse_log_line(line).ok_or_else(|| anyhow!("parse"))?;
        let timestamp = entry.get_timestamp();

        // Assert
        assert_eq!(timestamp, "10:30:45");
        Ok(())
    }

    #[test]
    fn get_attr_summary_with_max_len_truncates_to_given_length() -> anyhow::Result<()> {
        // Arrange: attr longer than requested max_len
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":1,"ctx":"","msg":"x","attr":{"longKey":"123456789012345678901234567890"}}"#;
        let max_len = 20;

        // Act
        let entry = parse_log_line(line).ok_or_else(|| anyhow!("parse"))?;
        let summary = entry.get_attr_summary_with_max_len(max_len);

        // Assert: truncated with ellipsis, length within limit
        assert!(summary.ends_with('…'));
        assert!(summary.chars().count() <= max_len + 1);
        Ok(())
    }
}
