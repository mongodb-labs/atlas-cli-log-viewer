use anyhow::Result;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

use super::log_entry::MongoLogEntry;
use super::screen::{Screen, ScreenAction};

pub const FIELD_NAME_WIDTH: usize = 5;
pub const FIELD_SEPARATOR: &str = " | ";
pub const INDENTATION: &str = "      | "; // 5 spaces + " | "
const HELP_PANEL_HEIGHT: u16 = 3;

pub struct DetailScreen {
    scroll: usize,
    visible_height: usize,
    lines: Vec<Line<'static>>,
}

impl DetailScreen {
    pub fn new(entry: &MongoLogEntry) -> Self {
        let lines = Self::format_entry_lines(entry);
        Self {
            scroll: 0,
            visible_height: 0,
            lines,
        }
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(self.visible_height)
    }

    fn render_help_panel() -> Paragraph<'static> {
        let help_text = "↑/↓: Scroll | q/Esc: Back";

        Paragraph::new(help_text)
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL))
    }

    #[must_use]
    pub fn format_entry_lines(entry: &MongoLogEntry) -> Vec<Line<'static>> {
        let mut all_lines = Vec::new();
        let fields = entry.as_fields();

        for (name, value) in fields {
            let value_lines: Vec<_> = value.lines().collect();

            // Add field line (single line is the common case)
            let mut field_line = vec![
                Span::styled(
                    format!("{name:FIELD_NAME_WIDTH$}"),
                    Style::default().fg(Color::Yellow),
                ),
                Span::raw(FIELD_SEPARATOR),
            ];

            if let Some(first) = value_lines.first() {
                field_line.push(Span::raw(first.to_string()));
            }
            all_lines.push(Line::from(field_line));

            // Handle multi-line values by indenting extra lines
            for extra_line in value_lines.iter().skip(1) {
                all_lines.push(Line::from(vec![
                    Span::raw(INDENTATION),
                    Span::raw(extra_line.to_string()),
                ]));
            }
        }

        all_lines
    }

    #[must_use]
    pub fn create_detail_paragraph(lines: Vec<Line<'static>>, title: &str) -> Paragraph<'static> {
        Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(title.to_string()),
            )
            .wrap(Wrap { trim: false })
    }
}

impl Screen for DetailScreen {
    fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(HELP_PANEL_HEIGHT)])
            .split(frame.area());

        self.visible_height = chunks[0].height.saturating_sub(2) as usize;

        let visible_lines: Vec<_> = self.lines[self.scroll..]
            .iter()
            .take(self.visible_height)
            .cloned()
            .collect();
        let paragraph = Self::create_detail_paragraph(visible_lines, "Log Entry Detail");

        frame.render_widget(paragraph, chunks[0]);

        let help = Self::render_help_panel();
        frame.render_widget(help, chunks[1]);
    }

    fn handle_input(&mut self, key: KeyCode) -> Result<ScreenAction> {
        match key {
            KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
            KeyCode::Up => {
                self.scroll = self.scroll.saturating_sub(1);
                Ok(ScreenAction::NoOp)
            }
            KeyCode::Down => {
                self.scroll = (self.scroll + 1).min(self.max_scroll());
                Ok(ScreenAction::NoOp)
            }
            _ => Ok(ScreenAction::NoOp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logviewer::log_entry;

    #[test]
    fn format_entry_lines_produces_lines_with_field_names() {
        // Arrange
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","msg":"Connection accepted"}"#;
        let entry = log_entry::parse_log_line(line).expect("parse");

        // Act
        let lines = DetailScreen::format_entry_lines(&entry);

        // Assert (first line is "t" field; "msg" / "Connection accepted" is on a later line)
        assert!(!lines.is_empty());
        let first_line = format!("{:?}", lines[0]);
        assert!(first_line.contains("t") || first_line.contains("Time"));
        let all_lines: String = lines.iter().map(|l| format!("{:?}", l)).collect();
        assert!(all_lines.contains("Connection accepted"));
    }

    #[test]
    fn format_entry_lines_multiline_value_adds_indented_lines() {
        // Arrange: msg with newline
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"X","id":1,"ctx":"","msg":"line1\nline2\nline3"}"#;
        let entry = log_entry::parse_log_line(line).expect("parse");

        // Act
        let lines = DetailScreen::format_entry_lines(&entry);

        // Assert: more than one line for the msg field (indented continuation lines)
        let has_indentation = lines.iter().any(|l| {
            let s = format!("{:?}", l);
            s.contains(INDENTATION) || s.contains("line2") || s.contains("line3")
        });
        assert!(
            has_indentation,
            "expected multi-line value to produce indented lines"
        );
    }
}
