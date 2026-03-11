use super::screen::{Screen, ScreenAction};
use super::viewer::ViewerScreen;
use anyhow::Result;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

pub struct MenuScreen {
    clusters: Vec<String>,
    list_state: ListState,
}

impl MenuScreen {
    pub fn new() -> Self {
        let clusters = crate::atlas::clusters::get_clusters()
            .into_iter()
            .map(String::from)
            .collect();
        let mut list_state = ListState::default();
        list_state.select(Some(0));

        Self {
            clusters,
            list_state,
        }
    }

    /// Build from a list of cluster names (for tests/snapshots). Skips cluster I/O.
    #[cfg(test)]
    pub fn from_clusters(clusters: Vec<String>) -> Self {
        let mut list_state = ListState::default();
        list_state.select(Some(0));
        Self {
            clusters,
            list_state,
        }
    }

    fn move_up(&mut self) {
        let selected = self.list_state.selected().unwrap_or(0);
        self.list_state.select(Some(selected.saturating_sub(1)));
    }

    fn move_down(&mut self) {
        let selected = self.list_state.selected().unwrap_or(0);
        let max_index = self.clusters.len().saturating_sub(1);
        self.list_state.select(Some((selected + 1).min(max_index)));
    }

    fn select_cluster(&self) -> Result<ScreenAction> {
        if let Some(selected) = self.list_state.selected() {
            let cluster_name = &self.clusters[selected];

            // Create viewer screen with the cluster name (it will load the logs internally)
            let viewer = ViewerScreen::new(cluster_name)?;
            Ok(ScreenAction::Push(Box::new(viewer)))
        } else {
            Ok(ScreenAction::NoOp)
        }
    }

    fn get_item_style(&self, index: usize) -> Style {
        if Some(index) == self.list_state.selected() {
            Style::default()
                .fg(Color::Black)
                .bg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        }
    }
}

impl Screen for MenuScreen {
    fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(frame.area());

        let items: Vec<ListItem> = self
            .clusters
            .iter()
            .enumerate()
            .map(|(i, cluster)| {
                let style = self.get_item_style(i);
                ListItem::new(cluster.clone()).style(style)
            })
            .collect();

        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Select a cluster"),
        );

        frame.render_stateful_widget(list, chunks[0], &mut self.list_state);

        let help = Paragraph::new("↑/↓: Scroll | Enter: Select | q/Esc: Quit")
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(help, chunks[1]);
    }

    fn handle_input(&mut self, key: KeyCode) -> Result<ScreenAction> {
        match key {
            KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
            KeyCode::Up => {
                self.move_up();
                Ok(ScreenAction::NoOp)
            }
            KeyCode::Down => {
                self.move_down();
                Ok(ScreenAction::NoOp)
            }
            KeyCode::Enter => self.select_cluster(),
            _ => Ok(ScreenAction::NoOp),
        }
    }
}
