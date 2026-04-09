use ratatui::{layout::Rect, Frame};

use super::message::Message;

pub trait Component {
    fn handle(&mut self, msg: Message) -> Option<Message>;
    fn render(&mut self, f: &mut Frame, area: Rect);
}
