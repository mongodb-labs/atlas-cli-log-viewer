use std::env;

use clap::{Args, Subcommand};

#[derive(Args, Default)]
pub struct LogViewerArgs {}

#[derive(Args)]
pub struct Cli {
    #[command(flatten)]
    pub args: LogViewerArgs,

    #[command(subcommand)]
    pub command: Option<PluginSubCommands>,
}

impl clap::Parser for Cli {}

impl clap::CommandFactory for Cli {
    fn command() -> clap::Command {
        let name = if is_plugin_mode() {
            "atlas"
        } else {
            "atlas-log-viewer"
        };
        <Self as clap::Args>::augment_args(clap::Command::new(name).bin_name(name))
    }

    fn command_for_update() -> clap::Command {
        let name = if is_plugin_mode() {
            "atlas"
        } else {
            "atlas-log-viewer"
        };
        <Self as clap::Args>::augment_args_for_update(clap::Command::new(name).bin_name(name))
    }
}

fn is_plugin_mode() -> bool {
    matches!(
        env::args().nth(1).as_deref(),
        Some("log-viewer") | Some("logviewer")
    )
}

#[derive(Subcommand)]
pub enum PluginSubCommands {
    #[command(hide = true, name = "log-viewer", alias = "logviewer")]
    LogViewer(LogViewerArgs),
}

impl From<Cli> for LogViewerArgs {
    fn from(cli: Cli) -> Self {
        match cli.command {
            Some(PluginSubCommands::LogViewer(args)) => args,
            None => cli.args,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[test]
    fn parse_direct_mode() {
        let args = ["bin"];
        let cli = Cli::parse_from(args);
        let _: LogViewerArgs = cli.into();
    }

    #[test]
    fn parse_plugin_mode() {
        let args = ["bin", "log-viewer"];
        let cli = Cli::parse_from(args);
        let _: LogViewerArgs = cli.into();
    }

    #[test]
    fn parse_plugin_mode_alias() {
        let args = ["bin", "logviewer"];
        let cli = Cli::parse_from(args);
        let _: LogViewerArgs = cli.into();
    }
}
