use crate::atlas;

use super::detail_screen::DetailScreen;
use super::log_entry::{self, MongoLogEntry};
use super::screen::{Screen, ScreenAction};
use super::table_view::{self, TableViewState};
use anyhow::Result;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

const TABLE_HEIGHT_PERCENT: u16 = 50;
const DETAIL_HEIGHT_PERCENT: u16 = 50;
const HELP_PANEL_HEIGHT: u16 = 3;
const TABLE_BORDER_AND_HEADER_HEIGHT: u16 = 3;
const MIN_VISIBLE_ROWS_FOR_PREVIEW: usize = 10;

pub struct ViewerScreen {
    entries: Vec<MongoLogEntry>,
    filename: String,
    table_state: TableViewState,
    table_visible_height: usize,
}

impl ViewerScreen {
    pub fn new(cluster_name: &str) -> Result<Self> {
        let content = atlas::clusters::get_cluster_log(cluster_name)?;

        let entries: Vec<_> = content
            .lines()
            .filter_map(log_entry::parse_log_line)
            .collect();

        Ok(Self {
            entries,
            filename: cluster_name.to_string(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        })
    }

    /// Build from in-memory entries (for tests/snapshots). Skips cluster I/O.
    #[cfg(test)]
    pub fn from_entries(entries: Vec<MongoLogEntry>, filename: impl Into<String>) -> Self {
        Self {
            entries,
            filename: filename.into(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        }
    }

    fn render_help_panel() -> Paragraph<'static> {
        let help_text = "↑/↓: Scroll | Enter: Full Detail | q/Esc: Back";

        Paragraph::new(help_text)
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL))
    }

    fn render_detail_preview(entry: &MongoLogEntry) -> Paragraph<'static> {
        let all_lines = DetailScreen::format_entry_lines(entry);
        DetailScreen::create_detail_paragraph(
            all_lines,
            "Log Entry Detail [Enter: Full Screen View]",
        )
    }

    fn render_table(&mut self, frame: &mut Frame, area: ratatui::layout::Rect) {
        self.table_visible_height =
            area.height.saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT) as usize;

        let table = table_view::render_table(
            &self.entries,
            &self.table_state,
            self.table_visible_height,
            &self.filename,
            area.width,
        );
        frame.render_widget(table, area);
    }

    fn render_preview(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        if let Some(entry) = self.entries.get(self.table_state.selected_index) {
            let detail = Self::render_detail_preview(entry);
            frame.render_widget(detail, area);
        }
    }
}

impl Screen for ViewerScreen {
    fn render(&mut self, frame: &mut Frame) {
        // Split screen into content area and help panel
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(HELP_PANEL_HEIGHT)])
            .split(frame.area());

        // Calculate if we have enough space for preview
        let content_height = main_chunks[0].height;
        let table_height_with_preview = (content_height * TABLE_HEIGHT_PERCENT / 100)
            .saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT)
            as usize;
        let show_preview = table_height_with_preview >= MIN_VISIBLE_ROWS_FOR_PREVIEW;

        // Render content area (table + optional preview)
        if show_preview {
            let content_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(TABLE_HEIGHT_PERCENT),
                    Constraint::Percentage(DETAIL_HEIGHT_PERCENT),
                ])
                .split(main_chunks[0]);

            self.render_table(frame, content_chunks[0]);
            self.render_preview(frame, content_chunks[1]);
        } else {
            self.render_table(frame, main_chunks[0]);
        }

        // Render help panel (always at the bottom)
        let help = Self::render_help_panel();
        frame.render_widget(help, main_chunks[1]);
    }

    fn handle_input(&mut self, key: KeyCode) -> Result<ScreenAction> {
        let max_index = self.entries.len().saturating_sub(1);

        match key {
            KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
            KeyCode::Enter => {
                if let Some(entry) = self.entries.get(self.table_state.selected_index) {
                    let detail_screen = DetailScreen::new(entry);
                    Ok(ScreenAction::Push(Box::new(detail_screen)))
                } else {
                    Ok(ScreenAction::NoOp)
                }
            }
            KeyCode::Up => {
                self.table_state.move_up();
                Ok(ScreenAction::NoOp)
            }
            KeyCode::Down => {
                self.table_state
                    .move_down(max_index, self.table_visible_height);
                Ok(ScreenAction::NoOp)
            }
            _ => Ok(ScreenAction::NoOp),
        }
    }
}
