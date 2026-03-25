use anyhow::Result;
use ratatui::{
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

#[must_use]
pub fn help_panel(text: &'static str) -> Paragraph<'static> {
    Paragraph::new(text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL))
}

pub enum ScreenAction {
    NoOp,
    Push(Box<dyn Screen>),
    Pop,
}

pub trait Screen {
    fn render(&mut self, frame: &mut Frame);
    fn handle_input(&mut self, key: crossterm::event::KeyCode) -> Result<ScreenAction>;
}
