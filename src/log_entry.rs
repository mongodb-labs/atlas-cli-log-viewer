use crate::logviewer::widgets::as_table::{AsTable, Cell};
use ratatui::{
    layout::Constraint,
    style::{Color, Style},
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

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

    /// `(year, month, day, hour, minute, second)` parsed from `t`. Strips any
    /// `.subsec` and trailing timezone (`Z` / `+HH:MM`); the filter compares
    /// these tuples directly via derived `Ord`.
    #[must_use]
    pub fn parsed_timestamp(&self) -> Option<(u16, u8, u8, u8, u8, u8)> {
        // Drop subseconds and timezone suffix.
        let head = self.t.split('.').next().unwrap_or(&self.t);
        let head = head.split(['Z', '+']).next().unwrap_or(head);
        let (date, time) = head.split_once('T')?;

        let mut d = date.split('-');
        let year: u16 = d.next()?.parse().ok()?;
        let month: u8 = d.next()?.parse().ok()?;
        let day: u8 = d.next()?.parse().ok()?;

        let mut t = time.splitn(3, ':');
        let hour: u8 = t.next()?.parse().ok()?;
        let minute: u8 = t.next()?.parse().ok()?;
        let second: u8 = t.next().and_then(|p| p.parse().ok()).unwrap_or(0);

        Some((year, month, day, hour, minute, second))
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

const MONGO_TABLE_CONSTRAINTS: [Constraint; 11] = [
    Constraint::Length(8),  // Time (HH:MM:SS)
    Constraint::Length(1),  // S
    Constraint::Length(8),  // Component
    Constraint::Length(6),  // ID
    Constraint::Fill(1),    // Context
    Constraint::Fill(4),    // Message
    Constraint::Length(6),  // Svc
    Constraint::Fill(2),    // Attr
    Constraint::Length(15), // Tags
    Constraint::Length(10), // Truncated
    Constraint::Length(10), // Size
];

#[must_use]
pub fn is_debug_severity(s: &str) -> bool {
    s == "D" || (s.starts_with('D') && s[1..].parse::<u8>().is_ok())
}

fn severity_style(s: &str) -> Style {
    match s {
        "E" => Style::default().fg(Color::Red),
        "W" => Style::default().fg(Color::Yellow),
        "I" => Style::default().fg(Color::Green),
        s if is_debug_severity(s) => Style::default().fg(Color::Cyan),
        _ => Style::default(),
    }
}

impl AsTable<11> for MongoLogEntry {
    fn headers() -> [&'static str; 11] {
        [
            "Time", "S", "Comp", "ID", "Ctx", "Msg", "Svc", "Attr", "Tags", "Trunc", "Size",
        ]
    }

    fn column_widths() -> [Constraint; 11] {
        MONGO_TABLE_CONSTRAINTS
    }

    fn row_cells(&self) -> [Cell; 11] {
        [
            self.get_timestamp().into(),
            Cell {
                content: self.s.clone(),
                style: Some(severity_style(&self.s)),
            },
            self.c.clone().into(),
            self.id.to_string().into(),
            self.ctx.clone().into(),
            self.msg.clone().into(),
            self.svc.clone().into(),
            self.attr.as_deref().unwrap_or("").to_string().into(),
            self.tags
                .as_ref()
                .map(|t| format!("{t:?}"))
                .unwrap_or_default()
                .into(),
            self.truncated.as_deref().unwrap_or("").to_string().into(),
            self.size.as_deref().unwrap_or("").to_string().into(),
        ]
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
}

#[cfg(test)]
mod as_table_tests {
    use super::*;
    use crate::logviewer::widgets::as_table::AsTable;
    use ratatui::style::{Color, Style};

    fn entry(line: &str) -> MongoLogEntry {
        parse_log_line(line).expect("fixture must parse")
    }

    const SIMPLE: &str = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","msg":"Connection accepted"}"#;
    const ERROR: &str = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"E","c":"NETWORK","id":1,"ctx":"","msg":"x"}"#;
    const WARNING: &str = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"W","c":"NETWORK","id":1,"ctx":"","msg":"x"}"#;

    #[test]
    fn headers_returns_11_elements() {
        let headers = MongoLogEntry::headers();
        assert_eq!(headers.len(), 11);
        assert_eq!(headers[0], "Time");
        assert_eq!(headers[1], "S");
        assert_eq!(headers[5], "Msg");
    }

    #[test]
    fn column_widths_returns_11_elements() {
        let widths = MongoLogEntry::column_widths();
        assert_eq!(widths.len(), 11);
    }

    #[test]
    fn row_cells_returns_11_cells() {
        let cells = entry(SIMPLE).row_cells();
        assert_eq!(cells.len(), 11);
    }

    #[test]
    fn row_cells_severity_error_has_red_style() {
        let cells = entry(ERROR).row_cells();
        assert_eq!(cells[1].style, Some(Style::default().fg(Color::Red)));
    }

    #[test]
    fn row_cells_severity_warning_has_yellow_style() {
        let cells = entry(WARNING).row_cells();
        assert_eq!(cells[1].style, Some(Style::default().fg(Color::Yellow)));
    }

    #[test]
    fn row_cells_severity_info_has_green_style() {
        let cells = entry(SIMPLE).row_cells();
        assert_eq!(cells[1].style, Some(Style::default().fg(Color::Green)));
    }

    #[test]
    fn row_cells_non_severity_columns_have_no_style() {
        let cells = entry(SIMPLE).row_cells();
        assert!(cells[0].style.is_none()); // Time
        assert!(cells[2].style.is_none()); // Component
        assert!(cells[5].style.is_none()); // Msg
    }

    #[test]
    fn row_cells_timestamp_is_time_only() {
        let cells = entry(SIMPLE).row_cells();
        assert_eq!(cells[0].content, "10:30:45");
    }
}
