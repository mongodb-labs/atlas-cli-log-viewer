use std::fmt;

use crate::log_entry::{is_debug_severity, MongoLogEntry};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeverityFilter {
    pub show_error: bool,
    pub show_warning: bool,
    pub show_info: bool,
    pub show_debug: bool,
}

impl Default for SeverityFilter {
    fn default() -> Self {
        Self {
            show_error: true,
            show_warning: true,
            show_info: true,
            show_debug: true,
        }
    }
}

impl SeverityFilter {
    /// Flip the flag for `focus`; returns `false` if `focus` is a time field.
    pub fn toggle(&mut self, focus: FilterFocus) -> bool {
        let flag = match focus {
            FilterFocus::SeverityError => &mut self.show_error,
            FilterFocus::SeverityWarning => &mut self.show_warning,
            FilterFocus::SeverityInfo => &mut self.show_info,
            FilterFocus::SeverityDebug => &mut self.show_debug,
            _ => return false,
        };
        *flag = !*flag;
        true
    }
}

/// `(year, month, day, hour, minute, second)`. Field order matters — derived
/// `Ord` gives lexicographic comparison for free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DateTime {
    /// Parse any prefix of "YYYY-MM-DD HH:MM:SS"; missing components default
    /// to the start of the period (month/day → 1, time → 00:00:00). The
    /// space may be a 'T'. Year must be a four-digit value.
    pub fn parse(s: &str) -> Option<Self> {
        let normalized = s.replacen('T', " ", 1);
        let (date, time) = normalized
            .split_once(' ')
            .unwrap_or((normalized.as_str(), ""));

        let mut d = date.split('-');
        let year: u16 = d.next()?.parse().ok()?;
        if !(1000..=9999).contains(&year) {
            return None;
        }
        let month: u8 = d.next().and_then(|p| p.parse().ok()).unwrap_or(1);
        let day: u8 = d.next().and_then(|p| p.parse().ok()).unwrap_or(1);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }

        let mut t = time.splitn(3, ':');
        let hour: u8 = t.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let minute: u8 = t.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let second: u8 = t.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }

        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }
}

impl From<(u16, u8, u8, u8, u8, u8)> for DateTime {
    fn from((year, month, day, hour, minute, second): (u16, u8, u8, u8, u8, u8)) -> Self {
        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        } = *self;
        write!(
            f,
            "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
        )
    }
}

/// In-progress text buffer for a date-time input (max 19 chars).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeInputBuffer {
    pub raw: String,
}

/// Auto-inserted separator characters at fixed positions in the buffer.
const TIME_SEPARATORS: [(usize, char); 5] = [(4, '-'), (7, '-'), (10, ' '), (13, ':'), (16, ':')];
const TIME_MAX_LEN: usize = 19;

impl TimeInputBuffer {
    pub fn push_char(&mut self, c: char) {
        if !c.is_ascii_digit() {
            return;
        }
        if let Some(&(_, sep)) = TIME_SEPARATORS
            .iter()
            .find(|(pos, _)| *pos == self.raw.len())
        {
            self.raw.push(sep);
        }
        if self.raw.len() < TIME_MAX_LEN {
            self.raw.push(c);
        }
    }

    pub fn pop_char(&mut self) {
        self.raw.pop();
        // Strip any exposed auto-separator so backspace deletes one logical char.
        if self.raw.chars().last().is_some_and(|c| !c.is_ascii_digit()) {
            self.raw.pop();
        }
    }

    pub fn parse(&self) -> Option<DateTime> {
        DateTime::parse(&self.raw)
    }

    pub fn display_with_cursor(&self) -> String {
        format!("{}|", self.raw)
    }
}

impl From<Option<DateTime>> for TimeInputBuffer {
    fn from(dt: Option<DateTime>) -> Self {
        Self {
            raw: dt.map(|t| t.to_string()).unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterState {
    pub severity: SeverityFilter,
    pub time_from: Option<DateTime>,
    pub time_to: Option<DateTime>,
    pub text: String,
}

impl FilterState {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn matches(&self, entry: &MongoLogEntry) -> bool {
        let sev_ok = match entry.s.as_str() {
            "E" => self.severity.show_error,
            "W" => self.severity.show_warning,
            "I" => self.severity.show_info,
            s if is_debug_severity(s) => self.severity.show_debug,
            _ => true,
        };
        if !sev_ok {
            return false;
        }
        if let Some(ts) = entry.parsed_timestamp() {
            let dt = DateTime::from(ts);
            if self.time_from.is_some_and(|from| dt < from) {
                return false;
            }
            if self.time_to.is_some_and(|to| dt > to) {
                return false;
            }
        }
        if !self.text.is_empty() {
            let needle = self.text.to_lowercase();
            if !entry.raw.to_lowercase().contains(&needle) {
                return false;
            }
        }
        true
    }

    pub fn time_value(&self, focus: FilterFocus) -> Option<DateTime> {
        match focus {
            FilterFocus::TimeFrom => self.time_from,
            FilterFocus::TimeTo => self.time_to,
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterFocus {
    SeverityError,
    SeverityWarning,
    SeverityInfo,
    SeverityDebug,
    TimeFrom,
    TimeTo,
    Text,
}

impl FilterFocus {
    pub fn next(self) -> Self {
        match self {
            Self::SeverityError => Self::SeverityWarning,
            Self::SeverityWarning => Self::SeverityInfo,
            Self::SeverityInfo => Self::SeverityDebug,
            Self::SeverityDebug => Self::TimeFrom,
            Self::TimeFrom => Self::TimeTo,
            Self::TimeTo => Self::Text,
            Self::Text => Self::SeverityError,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::SeverityError => Self::Text,
            Self::SeverityWarning => Self::SeverityError,
            Self::SeverityInfo => Self::SeverityWarning,
            Self::SeverityDebug => Self::SeverityInfo,
            Self::TimeFrom => Self::SeverityDebug,
            Self::TimeTo => Self::TimeFrom,
            Self::Text => Self::TimeTo,
        }
    }

    pub fn move_right(self) -> Self {
        match self {
            Self::SeverityError => Self::SeverityWarning,
            Self::SeverityWarning => Self::SeverityInfo,
            Self::SeverityInfo => Self::SeverityDebug,
            Self::SeverityDebug => Self::SeverityError,
            other => other,
        }
    }

    pub fn move_left(self) -> Self {
        match self {
            Self::SeverityError => Self::SeverityDebug,
            Self::SeverityWarning => Self::SeverityError,
            Self::SeverityInfo => Self::SeverityWarning,
            Self::SeverityDebug => Self::SeverityInfo,
            other => other,
        }
    }

    pub fn move_down(self) -> Self {
        match self {
            Self::SeverityError
            | Self::SeverityWarning
            | Self::SeverityInfo
            | Self::SeverityDebug => Self::TimeFrom,
            Self::TimeFrom => Self::TimeTo,
            Self::TimeTo => Self::Text,
            Self::Text => Self::SeverityError,
        }
    }

    pub fn move_up(self) -> Self {
        match self {
            Self::SeverityError
            | Self::SeverityWarning
            | Self::SeverityInfo
            | Self::SeverityDebug => Self::Text,
            Self::TimeFrom => Self::SeverityError,
            Self::TimeTo => Self::TimeFrom,
            Self::Text => Self::TimeTo,
        }
    }
}

/// Where Esc/Enter lands after an `EditingText` session — back to the
/// popup if the user got here from it, or all the way to Normal if entered
/// via the `/` shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEntry {
    Normal,
    FilterPopup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewerInputMode {
    Normal,
    Filter {
        focus: FilterFocus,
    },
    EditingTime {
        focus: FilterFocus,
        buffer: TimeInputBuffer,
        /// True until the user types a digit or presses Backspace. While
        /// `fresh`, the first digit press replaces the pre-filled buffer
        /// instead of appending to it.
        fresh: bool,
    },
    EditingText {
        buffer: String,
        fresh: bool,
        from: TextEntry,
    },
}

impl ViewerInputMode {
    pub fn focus(&self) -> Option<FilterFocus> {
        match self {
            Self::Filter { focus } | Self::EditingTime { focus, .. } => Some(*focus),
            Self::EditingText { .. } => Some(FilterFocus::Text),
            Self::Normal => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_entry::parse_log_line;

    fn entry(s: &str) -> MongoLogEntry {
        entry_with_msg(s, "x")
    }

    fn entry_with_msg(s: &str, msg: &str) -> MongoLogEntry {
        parse_log_line(&format!(
            r#"{{"t":{{"$date":"2024-01-15T10:00:00.000Z"}},"s":"{s}","c":"COMMAND","id":1,"ctx":"","msg":"{msg}"}}"#
        ))
        .expect("fixture must parse")
    }

    #[test]
    fn datetime_parse_full() {
        assert_eq!(
            DateTime::parse("2024-01-15 10:30:45"),
            Some(DateTime {
                year: 2024,
                month: 1,
                day: 15,
                hour: 10,
                minute: 30,
                second: 45
            })
        );
    }

    #[test]
    fn datetime_parse_year_only_defaults_to_jan_1_midnight() {
        assert_eq!(
            DateTime::parse("2025"),
            Some(DateTime {
                year: 2025,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0
            })
        );
    }

    #[test]
    fn datetime_parse_year_month_defaults_day_to_1() {
        assert_eq!(
            DateTime::parse("2025-03"),
            Some(DateTime {
                year: 2025,
                month: 3,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0
            })
        );
    }

    #[test]
    fn datetime_parse_through_hour_defaults_minute_second() {
        assert_eq!(
            DateTime::parse("2025-03-15 10"),
            Some(DateTime {
                year: 2025,
                month: 3,
                day: 15,
                hour: 10,
                minute: 0,
                second: 0
            })
        );
    }

    #[test]
    fn datetime_parse_rejects_short_year() {
        assert!(DateTime::parse("99").is_none());
        assert!(DateTime::parse("999").is_none());
    }

    #[test]
    fn datetime_parse_date_only_defaults_time_to_midnight() {
        assert_eq!(
            DateTime::parse("2024-01-15"),
            Some(DateTime {
                year: 2024,
                month: 1,
                day: 15,
                hour: 0,
                minute: 0,
                second: 0
            })
        );
    }

    #[test]
    fn datetime_parse_accepts_t_separator() {
        assert_eq!(
            DateTime::parse("2024-01-15T10:30:45"),
            DateTime::parse("2024-01-15 10:30:45")
        );
    }

    #[test]
    fn datetime_parse_rejects_out_of_range() {
        assert!(DateTime::parse("2024-13-01 00:00:00").is_none());
        assert!(DateTime::parse("2024-01-15 25:00:00").is_none());
        assert!(DateTime::parse("2024-01-15 10:60:00").is_none());
    }

    #[test]
    fn datetime_display_round_trips() {
        let dt = DateTime::parse("2024-01-15 09:05:03").unwrap();
        assert_eq!(dt.to_string(), "2024-01-15 09:05:03");
    }

    #[test]
    fn datetime_ordering_is_lexicographic() {
        let earlier = DateTime::parse("2024-01-15 10:30:45").unwrap();
        let later = DateTime::parse("2024-01-15 10:30:46").unwrap();
        let next_day = DateTime::parse("2024-01-16 00:00:00").unwrap();
        assert!(earlier < later);
        assert!(later < next_day);
    }

    #[test]
    fn time_input_buffer_auto_inserts_separators() {
        let mut buf = TimeInputBuffer::default();
        for c in "20240115103045".chars() {
            buf.push_char(c);
        }
        assert_eq!(buf.raw, "2024-01-15 10:30:45");
    }

    #[test]
    fn time_input_buffer_pop_strips_separator_with_digit() {
        let mut buf = TimeInputBuffer {
            raw: "2024-01-15 1".to_string(),
        };
        buf.pop_char();
        assert_eq!(buf.raw, "2024-01-15");
    }

    #[test]
    fn time_input_buffer_pop_strips_dash() {
        let mut buf = TimeInputBuffer {
            raw: "2024-0".to_string(),
        };
        buf.pop_char();
        assert_eq!(buf.raw, "2024");
    }

    #[test]
    fn filter_focus_tab_cycles_all_fields() {
        use FilterFocus::*;
        assert_eq!(SeverityError.next(), SeverityWarning);
        assert_eq!(SeverityDebug.next(), TimeFrom);
        assert_eq!(TimeTo.next(), Text);
        assert_eq!(Text.next(), SeverityError);
        assert_eq!(SeverityError.prev(), Text);
        assert_eq!(Text.prev(), TimeTo);
        assert_eq!(TimeFrom.prev(), SeverityDebug);
    }

    #[test]
    fn filter_focus_left_right_stays_in_severity_row() {
        use FilterFocus::*;
        assert_eq!(SeverityError.move_right(), SeverityWarning);
        assert_eq!(SeverityDebug.move_right(), SeverityError);
        assert_eq!(SeverityError.move_left(), SeverityDebug);
        // No-op on time/text fields
        assert_eq!(TimeFrom.move_right(), TimeFrom);
        assert_eq!(TimeTo.move_left(), TimeTo);
        assert_eq!(Text.move_right(), Text);
    }

    #[test]
    fn filter_focus_up_down_moves_between_rows() {
        use FilterFocus::*;
        assert_eq!(SeverityWarning.move_down(), TimeFrom);
        assert_eq!(TimeFrom.move_down(), TimeTo);
        assert_eq!(TimeTo.move_down(), Text);
        assert_eq!(Text.move_down(), SeverityError);
        assert_eq!(SeverityWarning.move_up(), Text);
        assert_eq!(TimeFrom.move_up(), SeverityError);
        assert_eq!(TimeTo.move_up(), TimeFrom);
        assert_eq!(Text.move_up(), TimeTo);
    }

    #[test]
    fn severity_toggle_flips_flag_and_reports_severity() {
        let mut sev = SeverityFilter::default();
        assert!(sev.toggle(FilterFocus::SeverityError));
        assert!(!sev.show_error);
        assert!(!sev.toggle(FilterFocus::TimeFrom));
    }

    #[test]
    fn debug_severity_variants_match_filter() {
        let mut f = FilterState::default();
        f.severity.show_debug = false;
        for code in &["D", "D1", "D2", "D3", "D4", "D5"] {
            assert!(!f.matches(&entry(code)), "{code} should be filtered out");
        }
        assert!(f.matches(&entry("I")));
        assert!(f.matches(&entry("W")));
        assert!(f.matches(&entry("E")));
    }

    #[test]
    fn text_filter_matches_substring_case_insensitive() {
        let f = FilterState {
            text: "CONN123".into(),
            ..Default::default()
        };
        assert!(f.matches(&entry_with_msg("I", "client conn123 accepted")));
        assert!(!f.matches(&entry_with_msg("I", "unrelated message")));
    }

    #[test]
    fn empty_text_is_noop() {
        let f = FilterState::default();
        assert!(f.matches(&entry_with_msg("I", "anything")));
    }
}
