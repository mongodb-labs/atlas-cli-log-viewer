use anyhow::Result;
use crossterm::event::{Event, EventStream};
use futures::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::sync::Arc;
use tokio::sync::mpsc;

use crate::atlas::{AtlasApi, AtlasApiClient, ClusterInfo, LogType};

use super::component::Component;
use super::components::{detail::DetailScreen, menu::MenuScreen, viewer::ViewerScreen};
use super::message::{Message, ScreenId};

pub struct Coordinator {
    api: Arc<dyn AtlasApi>,
    screens: Vec<Box<dyn Component>>,
    tx: mpsc::UnboundedSender<Message>,
    rx: mpsc::UnboundedReceiver<Message>,
}

impl Coordinator {
    pub fn new(api: Arc<dyn AtlasApi>, clusters: Vec<ClusterInfo>) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let screens: Vec<Box<dyn Component>> = vec![Box::new(MenuScreen::new(clusters))];
        Self {
            api,
            screens,
            tx,
            rx,
        }
    }

    fn make_component(&self, id: &ScreenId) -> Box<dyn Component> {
        match id {
            ScreenId::Viewer { cluster_name, .. } => {
                Box::new(ViewerScreen::new(cluster_name.clone()))
            }
            ScreenId::Detail(entry) => Box::new(DetailScreen::new(entry)),
        }
    }

    fn dispatch_load_logs(&self, hostname: String, _cluster_name: String) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = api.download_cluster_log(&hostname, LogType::Mongodb);
            tokio::pin!(result);

            loop {
                tokio::select! {
                    outcome = &mut result => {
                        let msg = match outcome {
                            Ok(entries) => Message::LogsLoaded(entries),
                            Err(e) => Message::LogError(format!("{e:#}")),
                        };
                        let _ = tx.send(msg);
                        break;
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_millis(80)) => {
                        let _ = tx.send(Message::Tick);
                    }
                }
            }
        });
    }

    // Returns true when the loop should stop.
    fn handle_message(&mut self, msg: Message) -> bool {
        match msg {
            Message::NoOp => {}
            Message::Exit => return true,
            Message::Pop => {
                self.screens.pop();
            }
            Message::Push(id) => {
                if let ScreenId::Viewer {
                    hostname,
                    cluster_name,
                } = id.as_ref()
                {
                    self.dispatch_load_logs(hostname.clone(), cluster_name.clone());
                }
                let component = self.make_component(&id);
                self.screens.push(component);
            }
            other => {
                if let Some(screen) = self.screens.last_mut() {
                    if let Some(response) = screen.handle(other) {
                        return self.handle_message(response);
                    }
                }
            }
        }
        false
    }

    pub async fn run(
        mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        let mut event_stream = EventStream::new();

        while !self.screens.is_empty() {
            terminal.draw(|f| {
                if let Some(screen) = self.screens.last_mut() {
                    let area = f.area();
                    screen.render(f, area);
                }
            })?;

            let msg = tokio::select! {
                event = event_stream.next() => {
                    match event {
                        Some(Ok(Event::Key(key))) => Message::Key(key),
                        Some(Err(e)) => return Err(e.into()),
                        _ => Message::NoOp,
                    }
                }
                Some(msg) = self.rx.recv() => msg,
            };

            if self.handle_message(msg) {
                break;
            }
        }

        Ok(())
    }
}

pub fn build_api() -> Result<Arc<dyn AtlasApi>> {
    Ok(Arc::new(AtlasApiClient::new(None)?))
}
