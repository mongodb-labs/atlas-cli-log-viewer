use ratatui::{
    layout::Constraint,
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Row, Table},
};

use super::log_entry::MongoLogEntry;

#[derive(Debug, Default)]
pub struct TableViewState {
    pub scroll: usize,
    pub selected_index: usize,
}

impl TableViewState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_up(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);

        if self.selected_index < self.scroll {
            self.scroll = self.selected_index;
        }
    }

    pub fn move_down(&mut self, max_index: usize, visible_height: usize) {
        self.selected_index = (self.selected_index + 1).min(max_index);

        if self.selected_index >= self.scroll + visible_height {
            self.scroll = self.selected_index.saturating_sub(visible_height - 1);
        }
    }
}

fn get_severity_style(severity: &str) -> Style {
    match severity {
        "E" => Style::default().fg(Color::Red),
        "W" => Style::default().fg(Color::Yellow),
        "I" => Style::default().fg(Color::Green),
        _ => Style::default(),
    }
}

pub fn render_table<'a>(
    entries: &'a [MongoLogEntry],
    state: &TableViewState,
    visible_height: usize,
    filename: &'a str,
) -> Table<'a> {
    let header = Row::new(vec![
        "Time", "S", "Comp", "ID", "Ctx", "Msg", "Svc", "Attr", "Tags", "Trunc", "Size",
    ])
    .style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );

    let rows: Vec<Row> = entries
        .iter()
        .enumerate()
        .skip(state.scroll)
        .take(visible_height)
        .map(|(global_idx, entry)| {
            let mut style = get_severity_style(&entry.s);

            if global_idx == state.selected_index {
                style = style.add_modifier(Modifier::BOLD).bg(Color::DarkGray);
            }

            Row::new(vec![
                entry.get_timestamp(),
                entry.s.clone(),
                entry.c.clone(),
                entry.id.to_string(),
                entry.ctx.clone(),
                entry.msg.clone(),
                entry.svc.clone(),
                entry.get_attr_summary(),
                entry.get_tags_summary(),
                entry.get_truncated_summary(),
                entry.get_size_summary(),
            ])
            .style(style)
        })
        .collect();

    Table::new(
        rows,
        [
            Constraint::Length(8),  // Time (HH:MM:SS)
            Constraint::Length(1),  // S
            Constraint::Length(8),  // Component (shortened)
            Constraint::Length(6),  // ID
            Constraint::Length(12), // Context (shortened)
            Constraint::Min(20),    // Message (expands, truncated with ellipsis at 50 chars)
            Constraint::Length(6),  // Svc
            Constraint::Length(20), // Attr (truncated)
            Constraint::Length(15), // Tags (truncated)
            Constraint::Length(10), // Truncated (truncated)
            Constraint::Length(10), // Size (truncated)
        ],
    )
    .header(header)
    .block(Block::default().borders(Borders::ALL).title(filename))
}
