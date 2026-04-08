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

    // Return a Notify to opt into event-driven wake-ups.
    fn update_notify(&self) -> Option<Arc<Notify>> {
        None
    }

    // Called when the Notify returned by update_notify() fires. Override to
    // inspect background work results and return an action. The default is a no-op.
    fn on_notify(&mut self) -> Result<ScreenAction> {
        Ok(ScreenAction::NoOp)
    }
}
