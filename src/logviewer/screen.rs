use std::sync::Arc;

use anyhow::Result;
use ratatui::Frame;
use tokio::sync::Notify;

pub enum ScreenAction {
    NoOp,
    Push(Box<dyn Screen>),
    Pop,
}

pub trait Screen {
    fn render(&mut self, frame: &mut Frame);
    fn handle_input(&mut self, key: crossterm::event::KeyCode) -> Result<ScreenAction>;

    fn update_notify(&self) -> Option<Arc<Notify>> {
        None
    }
}
