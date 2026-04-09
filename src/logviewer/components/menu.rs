use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

use crate::atlas::ClusterInfo;

use super::super::component::Component;
use super::super::message::{Message, ScreenId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Clusters,
    Hostnames,
}

pub struct MenuScreen {
    clusters: Vec<ClusterInfo>,
    cluster_state: ListState,
    hostname_state: ListState,
    focus: Focus,
}

impl MenuScreen {
    pub fn new(clusters: Vec<ClusterInfo>) -> Self {
        let mut cluster_state = ListState::default();
        cluster_state.select(Some(0));

        let mut hostname_state = ListState::default();
        hostname_state.select(Some(0));

        Self {
            clusters,
            cluster_state,
            hostname_state,
            focus: Focus::Clusters,
        }
    }

    fn selected_cluster(&self) -> Option<&ClusterInfo> {
        self.cluster_state
            .selected()
            .and_then(|i| self.clusters.get(i))
    }

    fn selected_hostnames(&self) -> &[String] {
        self.selected_cluster()
            .map(|c| c.hostnames.as_slice())
            .unwrap_or(&[])
    }

    fn move_cluster_up(&mut self) {
        let selected = self.cluster_state.selected().unwrap_or(0);
        self.cluster_state.select(Some(selected.saturating_sub(1)));
        self.hostname_state.select(Some(0));
    }

    fn move_cluster_down(&mut self) {
        let selected = self.cluster_state.selected().unwrap_or(0);
        let max = self.clusters.len().saturating_sub(1);
        self.cluster_state.select(Some((selected + 1).min(max)));
        self.hostname_state.select(Some(0));
    }

    fn move_hostname_up(&mut self) {
        let selected = self.hostname_state.selected().unwrap_or(0);
        self.hostname_state.select(Some(selected.saturating_sub(1)));
    }

    fn move_hostname_down(&mut self) {
        let selected = self.hostname_state.selected().unwrap_or(0);
        let max = self.selected_hostnames().len().saturating_sub(1);
        self.hostname_state.select(Some((selected + 1).min(max)));
    }

    fn enter_cluster(&mut self) {
        if !self.selected_hostnames().is_empty() {
            self.focus = Focus::Hostnames;
        }
    }

    fn push_viewer(&self) -> Option<Message> {
        let cluster = self.selected_cluster()?;
        let hostname_idx = self.hostname_state.selected().unwrap_or(0);
        let hostname = cluster.hostnames.get(hostname_idx)?.clone();
        let cluster_name = cluster.name.clone();
        Some(Message::Push(Box::new(ScreenId::Viewer {
            hostname,
            cluster_name,
        })))
    }

    fn highlight_style() -> Style {
        Style::default()
            .fg(Color::Black)
            .bg(Color::White)
            .add_modifier(Modifier::BOLD)
    }

    fn dim_highlight_style() -> Style {
        Style::default().fg(Color::Black).bg(Color::DarkGray)
    }
}

impl Component for MenuScreen {
    fn handle(&mut self, msg: Message) -> Option<Message> {
        match msg {
            Message::Key(key) => match self.focus {
                Focus::Clusters => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => Some(Message::Exit),
                    KeyCode::Up => {
                        self.move_cluster_up();
                        Some(Message::NoOp)
                    }
                    KeyCode::Down => {
                        self.move_cluster_down();
                        Some(Message::NoOp)
                    }
                    KeyCode::Enter => {
                        self.enter_cluster();
                        Some(Message::NoOp)
                    }
                    _ => Some(Message::NoOp),
                },
                Focus::Hostnames => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => {
                        self.focus = Focus::Clusters;
                        Some(Message::NoOp)
                    }
                    KeyCode::Up => {
                        self.move_hostname_up();
                        Some(Message::NoOp)
                    }
                    KeyCode::Down => {
                        self.move_hostname_down();
                        Some(Message::NoOp)
                    }
                    KeyCode::Enter => self.push_viewer().or(Some(Message::NoOp)),
                    _ => Some(Message::NoOp),
                },
            },
            _ => Some(Message::NoOp),
        }
    }

    fn render(&mut self, f: &mut Frame, area: Rect) {
        let outer = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(area);

        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(outer[0]);

        let cluster_items: Vec<ListItem> = self
            .clusters
            .iter()
            .map(|c| ListItem::new(c.name.clone()))
            .collect();

        let cluster_border_style = if self.focus == Focus::Clusters {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let cluster_highlight = if self.focus == Focus::Clusters {
            Self::highlight_style()
        } else {
            Self::dim_highlight_style()
        };

        let cluster_list = List::new(cluster_items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(cluster_border_style)
                    .title("Clusters"),
            )
            .highlight_style(cluster_highlight);

        f.render_stateful_widget(cluster_list, panes[0], &mut self.cluster_state);

        let hostnames = self.selected_hostnames().to_vec();
        let hostname_items: Vec<ListItem> =
            hostnames.iter().map(|h| ListItem::new(h.clone())).collect();

        let hostname_border_style = if self.focus == Focus::Hostnames {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let hostname_highlight = if self.focus == Focus::Hostnames {
            Self::highlight_style()
        } else {
            Self::dim_highlight_style()
        };

        let hostname_block_title = self
            .selected_cluster()
            .map(|c| format!("Hosts — {}", c.name))
            .unwrap_or_else(|| "Hosts".into());

        let hostname_list = List::new(hostname_items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(hostname_border_style)
                    .title(hostname_block_title),
            )
            .highlight_style(hostname_highlight);

        f.render_stateful_widget(hostname_list, panes[1], &mut self.hostname_state);

        let help_text = match self.focus {
            Focus::Clusters => "↑/↓: Scroll | Enter: Select cluster | q/Esc: Quit",
            Focus::Hostnames => "↑/↓: Scroll | Enter: View logs | Esc: Back to clusters",
        };
        let help = Paragraph::new(help_text)
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL));
        f.render_widget(help, outer[1]);
    }
}
