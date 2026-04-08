use super::screen::{Screen, ScreenAction};
use super::viewer::ViewerScreen;
use crate::atlas::{AtlasApi, ClusterInfo, LogType};
use crate::log_entry::MongoLogEntry;
use anyhow::Result;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use std::sync::Arc;
use throbber_widgets_tui::{Throbber, ThrobberState, BRAILLE_EIGHT};
use tokio::sync::{oneshot, Notify};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Clusters,
    Hostnames,
}

enum MenuState {
    Selecting,
    Loading {
        rx: oneshot::Receiver<Result<Vec<MongoLogEntry>>>,
        notify: Arc<Notify>,
        throbber_state: ThrobberState,
        cluster_name: String,
    },
    Error(String),
}

pub struct MenuScreen {
    clusters: Vec<ClusterInfo>,
    cluster_state: ListState,
    hostname_state: ListState,
    focus: Focus,
    api: Arc<dyn AtlasApi>,
    state: MenuState,
}

impl MenuScreen {
    pub fn new(clusters: Vec<ClusterInfo>, api: Arc<dyn AtlasApi>) -> Self {
        let mut cluster_state = ListState::default();
        cluster_state.select(Some(0));

        let mut hostname_state = ListState::default();
        hostname_state.select(Some(0));

        Self {
            clusters,
            cluster_state,
            hostname_state,
            focus: Focus::Clusters,
            api,
            state: MenuState::Selecting,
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
        self.reset_hostname_selection();
    }

    fn move_cluster_down(&mut self) {
        let selected = self.cluster_state.selected().unwrap_or(0);
        let max = self.clusters.len().saturating_sub(1);
        self.cluster_state.select(Some((selected + 1).min(max)));
        self.reset_hostname_selection();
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

    fn reset_hostname_selection(&mut self) {
        self.hostname_state.select(Some(0));
    }

    fn enter_cluster(&mut self) {
        if !self.selected_hostnames().is_empty() {
            self.focus = Focus::Hostnames;
        }
    }

    // Spawn a background tokio task to download logs for the selected hostname.
    // The task fires the notify every 80ms while running so the spinner
    // animates continuously, not just once on completion.
    fn start_loading(&mut self) {
        let cluster = match self.selected_cluster() {
            Some(c) => c,
            None => return,
        };
        let hostname_idx = self.hostname_state.selected().unwrap_or(0);
        let hostname = match cluster.hostnames.get(hostname_idx) {
            Some(h) => h.clone(),
            None => return,
        };
        let cluster_name = cluster.name.clone();
        let api = self.api.clone();
        let (tx, rx) = oneshot::channel();
        let notify = Arc::new(Notify::new());

        let task_notify = notify.clone();
        tokio::spawn(async move {
            let result = api.download_cluster_log(&hostname, LogType::Mongodb);
            tokio::pin!(result);

            loop {
                tokio::select! {
                    outcome = &mut result => {
                        tx.send(outcome).ok();
                        task_notify.notify_one();
                        break;
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_millis(80)) => {
                        task_notify.notify_one();
                    }
                }
            }
        });

        self.state = MenuState::Loading {
            rx,
            notify,
            throbber_state: ThrobberState::default(),
            cluster_name,
        };
    }

    // Check the oneshot channel without blocking — mirrors ViewerScreen::try_receive.
    // Uses std::mem::replace to take ownership of the state (and therefore rx)
    // so try_recv can run; restores Loading if the result is not yet available.
    fn try_receive(&mut self) -> Option<Result<Vec<MongoLogEntry>>> {
        let current = std::mem::replace(&mut self.state, MenuState::Error("receiving".to_string()));

        match current {
            MenuState::Loading {
                mut rx,
                notify,
                throbber_state,
                cluster_name,
            } => match rx.try_recv() {
                Ok(result) => Some(result),
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.state = MenuState::Loading {
                        rx,
                        notify,
                        throbber_state,
                        cluster_name,
                    };
                    None
                }
                Err(oneshot::error::TryRecvError::Closed) => Some(Err(anyhow::anyhow!(
                    "download task dropped without sending"
                ))),
            },
            other => {
                self.state = other;
                None
            }
        }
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

    // Render a centered spinner overlay while the background task is running.
    // Box width derived from the label so there is no excess blank space.
    fn render_loading_overlay(
        frame: &mut Frame,
        throbber_state: &mut ThrobberState,
        cluster_name: &str,
    ) {
        let label = format!(" Fetching logs for {}", cluster_name);
        // 2 (borders) + 1 (throbber char) + label length + 1 (right padding)
        let width = (label.len() as u16 + 4).min(frame.area().width);
        let area = centered_rect(width, 3, frame.area());
        frame.render_widget(Clear, area);

        let block = Block::default().borders(Borders::ALL).title("Loading");
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let throbber = Throbber::default().throbber_set(BRAILLE_EIGHT).label(label);
        frame.render_stateful_widget(throbber, inner, throbber_state);
    }

    // Render a centered error overlay; any key dismisses it
    fn render_error_overlay(frame: &mut Frame, message: &str) {
        let area = centered_rect(52, 6, frame.area());
        frame.render_widget(Clear, area);

        let block = Block::default()
            .borders(Borders::ALL)
            .title("Error")
            .style(Style::default().fg(Color::Red));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let text = Paragraph::new(format!("{}\n\nPress any key to continue", message))
            .wrap(Wrap { trim: true });
        frame.render_widget(text, inner);
    }
}

impl Screen for MenuScreen {
    fn render(&mut self, frame: &mut Frame) {
        let outer = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(frame.area());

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

        frame.render_stateful_widget(cluster_list, panes[0], &mut self.cluster_state);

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

        frame.render_stateful_widget(hostname_list, panes[1], &mut self.hostname_state);

        let help_text = match self.focus {
            Focus::Clusters => "↑/↓: Scroll | Enter: Select cluster | q/Esc: Quit",
            Focus::Hostnames => "↑/↓: Scroll | Enter: View logs | Esc: Back to clusters",
        };
        frame.render_widget(
            Paragraph::new(help_text)
                .style(Style::default().fg(Color::Gray))
                .block(Block::default().borders(Borders::ALL)),
            outer[1],
        );

        // Overlay rendered on top of the lists when not Selecting
        match &mut self.state {
            MenuState::Loading {
                throbber_state,
                cluster_name,
                ..
            } => {
                let name = cluster_name.clone();
                Self::render_loading_overlay(frame, throbber_state, &name);
            }
            MenuState::Error(msg) => {
                let msg = msg.clone();
                Self::render_error_overlay(frame, &msg);
            }
            MenuState::Selecting => {}
        }
    }

    fn handle_input(&mut self, key: KeyCode) -> Result<ScreenAction> {
        if matches!(self.state, MenuState::Loading { .. }) {
            return Ok(ScreenAction::NoOp);
        }
        if matches!(self.state, MenuState::Error(_)) {
            self.state = MenuState::Selecting;
            return Ok(ScreenAction::NoOp);
        }

        match self.focus {
            Focus::Clusters => match key {
                KeyCode::Char('q') | KeyCode::Esc => Ok(ScreenAction::Pop),
                KeyCode::Up => {
                    self.move_cluster_up();
                    Ok(ScreenAction::NoOp)
                }
                KeyCode::Down => {
                    self.move_cluster_down();
                    Ok(ScreenAction::NoOp)
                }
                KeyCode::Enter => {
                    self.enter_cluster();
                    Ok(ScreenAction::NoOp)
                }
                _ => Ok(ScreenAction::NoOp),
            },
            Focus::Hostnames => match key {
                KeyCode::Char('q') | KeyCode::Esc => {
                    self.focus = Focus::Clusters;
                    Ok(ScreenAction::NoOp)
                }
                KeyCode::Up => {
                    self.move_hostname_up();
                    Ok(ScreenAction::NoOp)
                }
                KeyCode::Down => {
                    self.move_hostname_down();
                    Ok(ScreenAction::NoOp)
                }
                KeyCode::Enter => {
                    self.start_loading();
                    Ok(ScreenAction::NoOp)
                }
                _ => Ok(ScreenAction::NoOp),
            },
        }
    }

    // Called by the event loop each time the Notify fires.
    // Advances the spinner and checks if loading is complete.
    fn on_notify(&mut self) -> Result<ScreenAction> {
        if let MenuState::Loading { throbber_state, .. } = &mut self.state {
            throbber_state.calc_next();
        } else {
            return Ok(ScreenAction::NoOp);
        }

        let cluster_name = if let MenuState::Loading { cluster_name, .. } = &self.state {
            cluster_name.clone()
        } else {
            return Ok(ScreenAction::NoOp);
        };

        match self.try_receive() {
            Some(Ok(entries)) => {
                self.state = MenuState::Selecting;
                Ok(ScreenAction::Push(Box::new(ViewerScreen::from_entries(
                    entries,
                    cluster_name,
                ))))
            }
            Some(Err(e)) => {
                self.state = MenuState::Error(e.to_string());
                Ok(ScreenAction::NoOp)
            }
            None => Ok(ScreenAction::NoOp),
        }
    }

    // Expose the notify while loading so the event loop wakes up for animation ticks.
    fn update_notify(&self) -> Option<Arc<Notify>> {
        if let MenuState::Loading { notify, .. } = &self.state {
            Some(notify.clone())
        } else {
            None
        }
    }
}

// Returns a Rect centered within `area` with the given width and height.
fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}
