use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Row, Table},
};

use super::log_entry::MongoLogEntry;

const TABLE_COLUMN_CONSTRAINTS: [Constraint; 11] = [
    Constraint::Length(8),  // Time (HH:MM:SS)
    Constraint::Length(1),  // S
    Constraint::Length(8),  // Component
    Constraint::Length(6),  // ID
    Constraint::Fill(1),    // Context (shortened)
    Constraint::Fill(4),    // Message (weight 2)
    Constraint::Length(6),  // Svc
    Constraint::Fill(2),    // Attr (weight 1)
    Constraint::Length(15), // Tags (truncated)
    Constraint::Length(10), // Truncated (truncated)
    Constraint::Length(10), // Size (truncated)
];

const ATTR_COLUMN_INDEX: usize = 7;
const MSG_COLUMN_INDEX: usize = 5;
const TRUNCATED_COLUMN_INDEX: usize = 6;

const ELLIPSIS_MARGIN: u16 = 6;
const DEFAULT_COLUMN_WIDTH: u16 = 20;
const BLOCK_BORDER_WIDTH: u16 = 2;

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

fn column_width(widths: &[Rect], index: usize) -> usize {
    widths
        .get(index)
        .map(|r| r.width)
        .unwrap_or(DEFAULT_COLUMN_WIDTH) as usize
}

pub fn render_table<'a>(
    entries: &'a [MongoLogEntry],
    state: &TableViewState,
    visible_height: usize,
    filename: &'a str,
    area_width: u16,
) -> Table<'a> {
    let widths = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(TABLE_COLUMN_CONSTRAINTS)
        .split(Rect::new(
            0,
            0,
            area_width.saturating_sub(BLOCK_BORDER_WIDTH),
            1,
        ));

    let msg_width = column_width(&widths, MSG_COLUMN_INDEX);
    let attr_width = column_width(&widths, ATTR_COLUMN_INDEX);
    let truncated_width = column_width(&widths, TRUNCATED_COLUMN_INDEX);

    let msg_max = msg_width.saturating_sub(ELLIPSIS_MARGIN as usize);
    let attr_max = attr_width.saturating_sub(ELLIPSIS_MARGIN as usize);
    let truncated_max = truncated_width.saturating_sub(ELLIPSIS_MARGIN as usize);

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
                entry.get_msg_summary_with_max_len(msg_max),
                entry.svc.clone(),
                entry.get_attr_summary_with_max_len(attr_max),
                entry.get_tags_summary(),
                entry.get_truncated_summary_with_max_len(truncated_max),
                entry.get_size_summary(),
            ])
            .style(style)
        })
        .collect();

    Table::new(rows, TABLE_COLUMN_CONSTRAINTS)
        .header(header)
        .block(Block::default().borders(Borders::ALL).title(filename))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_view_state_new_defaults_to_zero() {
        // Arrange & Act
        let state = TableViewState::new();

        // Assert
        assert_eq!(state.scroll, 0);
        assert_eq!(state.selected_index, 0);
    }

    #[test]
    fn move_up_at_top_does_not_go_negative() {
        // Arrange
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 0,
        };

        // Act
        state.move_up();

        // Assert
        assert_eq!(state.selected_index, 0);
        assert_eq!(state.scroll, 0);
    }

    #[test]
    fn move_up_decrements_selected_and_adjusts_scroll() {
        // Arrange
        let mut state = TableViewState {
            scroll: 2,
            selected_index: 3,
        };

        // Act
        state.move_up();

        // Assert
        assert_eq!(state.selected_index, 2);
        assert_eq!(state.scroll, 2);
    }

    #[test]
    fn move_down_respects_max_index() {
        // Arrange
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 2,
        };
        let max_index = 2;
        let visible_height = 5;

        // Act
        state.move_down(max_index, visible_height);

        // Assert (already at max)
        assert_eq!(state.selected_index, 2);
    }

    #[test]
    fn move_down_increments_and_scrolls_when_at_bottom() {
        // Arrange
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 2,
        };
        let max_index = 10;
        let visible_height = 3;

        // Act
        state.move_down(max_index, visible_height);

        // Assert
        assert_eq!(state.selected_index, 3);
        assert_eq!(state.scroll, 1);
    }
}
