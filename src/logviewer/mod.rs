mod detail_screen;
pub mod loader;
mod log_entry;
mod menu;
mod screen;
mod table_view;
mod viewer;

#[cfg(test)]
mod snapshot_tests;

use anyhow::Result;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use screen::{Screen, ScreenAction};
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

pub fn view_log() -> Result<()> {
    let mut manager = TerminalManager::new()?;
    let mut screens: Vec<Box<dyn Screen>> = vec![Box::new(menu::MenuScreen::new())];

    while !screens.is_empty() {
        let current = screens.last_mut().unwrap();
        manager.terminal.draw(|f| current.render(f))?;

        let action = if let Event::Key(key) = event::read()? {
            current.handle_input(key.code)?
        } else {
            ScreenAction::NoOp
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
