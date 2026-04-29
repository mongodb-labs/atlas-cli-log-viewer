use ratatui::{
    layout::{Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Cell as RatatuiCell, Row, Table},
};

use crate::logviewer::widgets::as_table::AsTable;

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

fn truncate_with_ellipsis(s: &str, max_len: usize) -> String {
    const ELLIPSIS: &str = "…";
    let char_count = s.chars().count();
    if char_count > max_len {
        let truncate_at = max_len.saturating_sub(ELLIPSIS.chars().count());
        let truncated: String = s.chars().take(truncate_at).collect();
        format!("{truncated}{ELLIPSIS}")
    } else {
        s.to_string()
    }
}

pub fn render_table<'a, const N: usize, T: AsTable<N>>(
    entries: &'a [T],
    state: &TableViewState,
    visible_height: usize,
    filename: &'a str,
    area_width: u16,
) -> Table<'a> {
    let column_spacing: u16 = N.saturating_sub(1) as u16;
    let widths = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(T::column_widths())
        .split(Rect::new(
            0,
            0,
            area_width.saturating_sub(BLOCK_BORDER_WIDTH + column_spacing),
            1,
        ));

    let col_pixel_widths: Vec<usize> = (0..N)
        .map(|i| {
            widths
                .get(i)
                .map(|r| r.width)
                .unwrap_or(DEFAULT_COLUMN_WIDTH) as usize
        })
        .collect();

    let header = Row::new(T::headers()).style(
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
            let is_selected = global_idx == state.selected_index;
            let cells = entry.row_cells();

            let ratatui_cells: Vec<RatatuiCell> = cells
                .into_iter()
                .zip(col_pixel_widths.iter())
                .map(|(cell, &col_width)| {
                    let content = truncate_with_ellipsis(&cell.content, col_width);
                    let base_style = cell.style.unwrap_or_default();
                    let style = if is_selected {
                        base_style.add_modifier(Modifier::BOLD).bg(Color::DarkGray)
                    } else {
                        base_style
                    };
                    RatatuiCell::new(content).style(style)
                })
                .collect();

            Row::new(ratatui_cells)
        })
        .collect();

    Table::new(rows, T::column_widths())
        .header(header)
        .block(Block::default().borders(Borders::ALL).title(filename))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_view_state_new_defaults_to_zero() {
        let state = TableViewState::new();
        assert_eq!(state.scroll, 0);
        assert_eq!(state.selected_index, 0);
    }

    #[test]
    fn move_up_at_top_does_not_go_negative() {
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 0,
        };
        state.move_up();
        assert_eq!(state.selected_index, 0);
        assert_eq!(state.scroll, 0);
    }

    #[test]
    fn move_up_decrements_selected_and_adjusts_scroll() {
        let mut state = TableViewState {
            scroll: 2,
            selected_index: 3,
        };
        state.move_up();
        assert_eq!(state.selected_index, 2);
        assert_eq!(state.scroll, 2);
    }

    #[test]
    fn move_down_respects_max_index() {
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 2,
        };
        state.move_down(2, 5);
        assert_eq!(state.selected_index, 2);
    }

    #[test]
    fn move_down_increments_and_scrolls_when_at_bottom() {
        let mut state = TableViewState {
            scroll: 0,
            selected_index: 2,
        };
        state.move_down(10, 3);
        assert_eq!(state.selected_index, 3);
        assert_eq!(state.scroll, 1);
    }
}
