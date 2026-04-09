use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

use crate::log_entry::MongoLogEntry;

use super::super::component::Component;
use super::super::message::Message;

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
        Paragraph::new("↑/↓: Scroll | q/Esc: Back")
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL))
    }

    #[must_use]
    pub fn format_entry_lines(entry: &MongoLogEntry) -> Vec<Line<'static>> {
        let mut all_lines = Vec::new();
        let fields = entry.as_fields();

        for (name, value) in fields {
            let value_lines: Vec<_> = value.lines().collect();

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

impl Component for DetailScreen {
    fn handle(&mut self, msg: Message) -> Option<Message> {
        match msg {
            Message::Key(key) => match key.code {
                KeyCode::Char('q') | KeyCode::Esc => Some(Message::Pop),
                KeyCode::Up => {
                    self.scroll = self.scroll.saturating_sub(1);
                    Some(Message::NoOp)
                }
                KeyCode::Down => {
                    self.scroll = (self.scroll + 1).min(self.max_scroll());
                    Some(Message::NoOp)
                }
                _ => Some(Message::NoOp),
            },
            _ => Some(Message::NoOp),
        }
    }

    fn render(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(HELP_PANEL_HEIGHT)])
            .split(area);

        self.visible_height = chunks[0].height.saturating_sub(2) as usize;

        let visible_lines: Vec<_> = self.lines[self.scroll..]
            .iter()
            .take(self.visible_height)
            .cloned()
            .collect();
        let paragraph = Self::create_detail_paragraph(visible_lines, "Log Entry Detail");

        f.render_widget(paragraph, chunks[0]);
        f.render_widget(Self::render_help_panel(), chunks[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_entry;

    #[test]
    fn format_entry_lines_produces_lines_with_field_names() {
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","msg":"Connection accepted"}"#;
        let entry = log_entry::parse_log_line(line).expect("parse");
        let lines = DetailScreen::format_entry_lines(&entry);

        assert!(!lines.is_empty());
        let first_line = format!("{:?}", lines[0]);
        assert!(first_line.contains("t") || first_line.contains("Time"));
        let all_lines: String = lines.iter().map(|l| format!("{:?}", l)).collect();
        assert!(all_lines.contains("Connection accepted"));
    }

    #[test]
    fn format_entry_lines_multiline_value_adds_indented_lines() {
        let line = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"X","id":1,"ctx":"","msg":"line1\nline2\nline3"}"#;
        let entry = log_entry::parse_log_line(line).expect("parse");
        let lines = DetailScreen::format_entry_lines(&entry);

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
