pub mod component;
pub mod components;
pub mod coordinator;
pub mod filter;
pub mod message;
pub mod widgets;

#[cfg(test)]
mod loader;

#[cfg(test)]
mod snapshot_tests;

use anyhow::Result;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;

struct TerminalManager {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
}

impl TerminalManager {
    fn new() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.clear()?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalManager {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

pub async fn view_log() -> Result<()> {
    let api = coordinator::build_api()?;
    let clusters = api.list_clusters().await?;

    let mut manager = TerminalManager::new()?;
    coordinator::Coordinator::new(api, clusters)
        .run(&mut manager.terminal)
        .await
}
