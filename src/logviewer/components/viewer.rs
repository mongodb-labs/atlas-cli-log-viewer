use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use throbber_widgets_tui::{Throbber, ThrobberState, BRAILLE_EIGHT};

use crate::log_entry::MongoLogEntry;

use super::super::component::Component;
use super::super::message::{Message, ScreenId};
use super::super::widgets::table::{self, TableViewState};
use super::detail::DetailScreen;

const TABLE_HEIGHT_PERCENT: u16 = 50;
const DETAIL_HEIGHT_PERCENT: u16 = 50;
const HELP_PANEL_HEIGHT: u16 = 3;
const TABLE_BORDER_AND_HEADER_HEIGHT: u16 = 3;
const MIN_VISIBLE_ROWS_FOR_PREVIEW: usize = 10;

enum ViewerState {
    Loading(ThrobberState),
    Loaded(Vec<MongoLogEntry>),
    Error(String),
}

pub struct ViewerScreen {
    state: ViewerState,
    cluster_name: String,
    table_state: TableViewState,
    table_visible_height: usize,
}

impl ViewerScreen {
    pub fn new(cluster_name: impl Into<String>) -> Self {
        Self {
            state: ViewerState::Loading(ThrobberState::default()),
            cluster_name: cluster_name.into(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        }
    }

    #[cfg(test)]
    pub fn from_entries(entries: Vec<MongoLogEntry>, filename: impl Into<String>) -> Self {
        Self {
            state: ViewerState::Loaded(entries),
            cluster_name: filename.into(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        }
    }

    fn entries(&self) -> &[MongoLogEntry] {
        match &self.state {
            ViewerState::Loaded(entries) => entries,
            _ => &[],
        }
    }

    fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
        let x = area.x + (area.width.saturating_sub(width)) / 2;
        let y = area.y + (area.height.saturating_sub(height)) / 2;
        Rect::new(x, y, width.min(area.width), height.min(area.height))
    }

    fn render_help_panel() -> Paragraph<'static> {
        Paragraph::new("↑/↓: Scroll | Enter: Full Detail | q/Esc: Back")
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

    fn render_table(&mut self, f: &mut Frame, area: Rect) {
        self.table_visible_height =
            area.height.saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT) as usize;

        let widget = table::render_table(
            self.entries(),
            &self.table_state,
            self.table_visible_height,
            &self.cluster_name,
            area.width,
        );
        f.render_widget(widget, area);
    }

    fn render_preview(&self, f: &mut Frame, area: Rect) {
        if let Some(entry) = self.entries().get(self.table_state.selected_index) {
            let detail = Self::render_detail_preview(entry);
            f.render_widget(detail, area);
        }
    }

    fn render_loading(&mut self, f: &mut Frame, area: Rect) {
        let label = format!(" Fetching logs for {}", self.cluster_name);
        let width = (label.len() as u16 + 4).min(area.width);
        let spinner_area = Self::centered_rect(width, 3, area);

        let block = Block::default().borders(Borders::ALL).title("Loading");
        let inner = block.inner(spinner_area);
        f.render_widget(block, spinner_area);

        let throbber = Throbber::default().throbber_set(BRAILLE_EIGHT).label(label);
        if let ViewerState::Loading(ref mut state) = self.state {
            f.render_stateful_widget(throbber, inner, state);
        }
    }

    fn render_error(&self, f: &mut Frame, area: Rect, msg: &str) {
        let dialog_area = Self::centered_rect(52, 6, area);
        f.render_widget(Clear, dialog_area);

        let block = Block::default()
            .borders(Borders::ALL)
            .title("Error")
            .style(Style::default().fg(Color::Red));
        let inner = block.inner(dialog_area);
        f.render_widget(block, dialog_area);

        let text = Paragraph::new(format!("{}\n\nPress any key to go back", msg))
            .wrap(Wrap { trim: true });
        f.render_widget(text, inner);
    }

    fn render_loaded(&mut self, f: &mut Frame, area: Rect) {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(HELP_PANEL_HEIGHT)])
            .split(area);

        let content_height = main_chunks[0].height;
        let table_height_with_preview = (content_height * TABLE_HEIGHT_PERCENT / 100)
            .saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT)
            as usize;
        let show_preview = table_height_with_preview >= MIN_VISIBLE_ROWS_FOR_PREVIEW;

        if show_preview {
            let content_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(TABLE_HEIGHT_PERCENT),
                    Constraint::Percentage(DETAIL_HEIGHT_PERCENT),
                ])
                .split(main_chunks[0]);

            self.render_table(f, content_chunks[0]);
            self.render_preview(f, content_chunks[1]);
        } else {
            self.render_table(f, main_chunks[0]);
        }

        f.render_widget(Self::render_help_panel(), main_chunks[1]);
    }
}

impl Component for ViewerScreen {
    fn handle(&mut self, msg: Message) -> Option<Message> {
        match msg {
            Message::LogsLoaded(entries) => {
                self.state = ViewerState::Loaded(entries);
                Some(Message::NoOp)
            }
            Message::LogError(e) => {
                self.state = ViewerState::Error(e);
                Some(Message::NoOp)
            }
            Message::Tick => {
                if let ViewerState::Loading(ref mut state) = self.state {
                    state.calc_next();
                }
                Some(Message::NoOp)
            }
            Message::Key(key) => match &self.state {
                ViewerState::Loading(_) => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => Some(Message::Pop),
                    _ => Some(Message::NoOp),
                },
                ViewerState::Error(_) => Some(Message::Pop),
                ViewerState::Loaded(entries) => {
                    let max_index = entries.len().saturating_sub(1);
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => Some(Message::Pop),
                        KeyCode::Enter => {
                            let entry = entries.get(self.table_state.selected_index)?.clone();
                            Some(Message::Push(Box::new(ScreenId::Detail(Box::new(entry)))))
                        }
                        KeyCode::Up => {
                            self.table_state.move_up();
                            Some(Message::NoOp)
                        }
                        KeyCode::Down => {
                            self.table_state
                                .move_down(max_index, self.table_visible_height);
                            Some(Message::NoOp)
                        }
                        _ => Some(Message::NoOp),
                    }
                }
            },
            _ => Some(Message::NoOp),
        }
    }

    fn render(&mut self, f: &mut Frame, area: Rect) {
        match &self.state {
            ViewerState::Loading(_) => self.render_loading(f, area),
            ViewerState::Loaded(_) => self.render_loaded(f, area),
            ViewerState::Error(msg) => {
                let msg = msg.clone();
                self.render_error(f, area, &msg);
            }
        }
    }
}
