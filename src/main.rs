use anyhow::Result;
use args::{Cli, LogViewerArgs};
use clap::Parser;

mod args;
mod atlas;
pub mod log_entry;
mod logviewer;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let _args: LogViewerArgs = Cli::parse().into();
    logviewer::view_log().await
}
