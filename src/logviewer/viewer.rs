use super::detail_screen::DetailScreen;
use super::screen::{Screen, ScreenAction};
use super::table_view::{self, TableViewState};
use crate::atlas::{AtlasApi, LogType};
use crate::log_entry::MongoLogEntry;
use anyhow::Result;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use std::sync::Arc;
use tokio::sync::{oneshot, Notify};

const TABLE_HEIGHT_PERCENT: u16 = 50;
const DETAIL_HEIGHT_PERCENT: u16 = 50;
const HELP_PANEL_HEIGHT: u16 = 3;
const TABLE_BORDER_AND_HEADER_HEIGHT: u16 = 3;
const MIN_VISIBLE_ROWS_FOR_PREVIEW: usize = 10;

enum ViewerState {
    Loading(oneshot::Receiver<Result<Vec<MongoLogEntry>>>),
    Loaded(Vec<MongoLogEntry>),
    Error(String),
}

pub struct ViewerScreen {
    state: ViewerState,
    notify: Arc<Notify>,
    cluster_name: String,
    table_state: TableViewState,
    table_visible_height: usize,
}

impl ViewerScreen {
    pub fn new(api: Arc<dyn AtlasApi>, hostname: &str, cluster_name: &str) -> Self {
        let (tx, rx) = oneshot::channel();
        let notify = Arc::new(Notify::new());

        let task_notify = notify.clone();
        let hostname = hostname.to_string();
        tokio::spawn(async move {
            let result = api.download_cluster_log(&hostname, LogType::Mongodb).await;
            let _ = tx.send(result);
            task_notify.notify_one();
        });

        Self {
            state: ViewerState::Loading(rx),
            notify,
            cluster_name: cluster_name.to_string(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        }
    }

    #[cfg(test)]
    pub fn from_entries(entries: Vec<MongoLogEntry>, filename: impl Into<String>) -> Self {
        Self {
            state: ViewerState::Loaded(entries),
            notify: Arc::new(Notify::new()),
            cluster_name: filename.into(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
        }
    }

    fn try_receive(&mut self) {
        let current = std::mem::replace(
            &mut self.state,
            ViewerState::Error("state taken".to_string()),
        );

        self.state = match current {
            ViewerState::Loading(mut rx) => match rx.try_recv() {
                Ok(Ok(entries)) => ViewerState::Loaded(entries),
                Ok(Err(e)) => ViewerState::Error(format!("{e:#}")),
                Err(oneshot::error::TryRecvError::Empty) => ViewerState::Loading(rx),
                Err(oneshot::error::TryRecvError::Closed) => {
                    ViewerState::Error("download task dropped without sending".to_string())
                }
            },
            other => other,
        };
    }

    fn entries(&self) -> &[MongoLogEntry] {
        match &self.state {
            ViewerState::Loaded(entries) => entries,
            _ => &[],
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
            self.entries(),
            &self.table_state,
            self.table_visible_height,
            &self.cluster_name,
            area.width,
        );
        frame.render_widget(table, area);
    }

    fn render_preview(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        if let Some(entry) = self.entries().get(self.table_state.selected_index) {
            let detail = Self::render_detail_preview(entry);
            frame.render_widget(detail, area);
        }
    }

    fn render_loading(&self, frame: &mut Frame) {
        let text = format!("Loading logs for {}...", self.cluster_name);
        let paragraph = Paragraph::new(text)
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Loading"));
        frame.render_widget(paragraph, frame.area());
    }

    fn render_error(&self, frame: &mut Frame, msg: &str) {
        let text = format!("Error: {msg}");
        let paragraph = Paragraph::new(text)
            .style(Style::default().fg(Color::Red))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Error"));
        frame.render_widget(paragraph, frame.area());
    }

    fn render_loaded(&mut self, frame: &mut Frame) {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(HELP_PANEL_HEIGHT)])
            .split(frame.area());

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

            self.render_table(frame, content_chunks[0]);
            self.render_preview(frame, content_chunks[1]);
        } else {
            self.render_table(frame, main_chunks[0]);
        }

        let help = Self::render_help_panel();
        frame.render_widget(help, main_chunks[1]);
    }
}

impl Screen for ViewerScreen {
    fn render(&mut self, frame: &mut Frame) {
        self.try_receive();

        match &self.state {
            ViewerState::Loading(_) => self.render_loading(frame),
            ViewerState::Loaded(_) => self.render_loaded(frame),
            ViewerState::Error(msg) => {
                let msg = msg.clone();
                self.render_error(frame, &msg);
            }
        }
    }

    fn handle_input(&mut self, key: KeyCode) -> Result<ScreenAction> {
        match &self.state {
            ViewerState::Loading(_) | ViewerState::Error(_) => match key {
                KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
                _ => Ok(ScreenAction::NoOp),
            },
            ViewerState::Loaded(entries) => {
                let max_index = entries.len().saturating_sub(1);

                match key {
                    KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
                    KeyCode::Enter => {
                        if let Some(entry) = entries.get(self.table_state.selected_index) {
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
    }

    fn update_notify(&self) -> Option<Arc<Notify>> {
        match &self.state {
            ViewerState::Loading(_) => Some(self.notify.clone()),
            _ => None,
        }
    }
}
