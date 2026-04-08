mod detail_screen;
#[cfg(test)]
mod loader;
mod menu;
mod screen;
mod table_view;
mod viewer;

#[cfg(test)]
mod snapshot_tests;

use crate::atlas::{AtlasApi, AtlasApiClient};
use anyhow::Result;
use crossterm::{
    event::{Event, EventStream},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};
use screen::{Screen, ScreenAction};
use std::io;
use std::sync::Arc;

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
    let api: Arc<dyn AtlasApi> = Arc::new(AtlasApiClient::new(None)?);
    let clusters = api.list_clusters().await?;

    let mut manager = TerminalManager::new()?;
    let mut screens: Vec<Box<dyn Screen>> = vec![Box::new(menu::MenuScreen::new(clusters, api))];
    let mut event_stream = EventStream::new();

    while !screens.is_empty() {
        let current = screens.last_mut().unwrap();
        manager.terminal.draw(|f| current.render(f))?;

        let action = if let Some(notify) = current.update_notify() {
            tokio::select! {
                event = event_stream.next() => {
                    match event {
                        Some(Ok(Event::Key(key))) => current.handle_input(key.code)?,
                        Some(Err(e)) => return Err(e.into()),
                        _ => ScreenAction::NoOp,
                    }
                }
                // Notify fired (animation tick or load complete)
                _ = notify.notified() => current.on_notify()?,
            }
        } else {
            match event_stream.next().await {
                Some(Ok(Event::Key(key))) => current.handle_input(key.code)?,
                Some(Err(e)) => return Err(e.into()),
                _ => ScreenAction::NoOp,
            }
        };

        match action {
            ScreenAction::NoOp => {}
            ScreenAction::Push(screen) => screens.push(screen),
            ScreenAction::Pop => {
                screens.pop();
            }
        }
    }

    Ok(())
}
