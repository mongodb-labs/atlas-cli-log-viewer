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

pub fn view_log() -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    // Initialize screen stack with menu showing clusters
    let mut screen_stack: Vec<Box<dyn Screen>> = vec![Box::new(menu::MenuScreen::new())];

    // Main event loop
    let result = loop {
        if let Some(current_screen) = screen_stack.last_mut() {
            terminal.draw(|f| current_screen.render(f))?;

            if let Event::Key(key) = event::read()? {
                match current_screen.handle_input(key.code)? {
                    ScreenAction::NoOp => {}
                    ScreenAction::Push(new_screen) => {
                        screen_stack.push(new_screen);
                    }
                    ScreenAction::Pop => {
                        screen_stack.pop();
                        if screen_stack.is_empty() {
                            break Ok(());
                        }
                    }
                }
            }
        } else {
            break Ok(());
        }
    };

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}
