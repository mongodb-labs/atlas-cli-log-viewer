use crate::log_entry::MongoLogEntry;
use crossterm::event::KeyEvent;

#[derive(Debug, Clone)]
pub enum ScreenId {
    Viewer {
        hostname: String,
        cluster_name: String,
    },
    Detail(Box<MongoLogEntry>),
}

#[derive(Debug, Clone)]
pub enum Message {
    // From crossterm
    Key(KeyEvent),
    // Navigation
    Push(Box<ScreenId>),
    Pop,
    Exit,
    // Async
    LogsLoaded(Vec<MongoLogEntry>),
    LogError(String),
    Tick,
    NoOp,
}
