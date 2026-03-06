use anyhow::Result;
use ratatui::Frame;

pub enum ScreenAction {
    NoOp,
    Push(Box<dyn Screen>),
    Pop,
}

pub trait Screen {
    fn render(&mut self, frame: &mut Frame);
    fn handle_input(&mut self, key: crossterm::event::KeyCode) -> Result<ScreenAction>;
}
