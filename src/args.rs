use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    command: PluginSubCommands,
}

#[derive(Subcommand)]
pub enum PluginSubCommands {
    /// Plugin root subcommand
    RsExample {
        #[command(subcommand)]
        command: PluginCommand,
    },
}

#[derive(Subcommand)]
pub enum PluginCommand {
    /// The Hello World command
    Hello,
    /// Prints environment variables
    Printenv,
    /// Reads name and prints it
    Stdinreader,
    /// View logs
    Viewlog,
}

impl From<Cli> for PluginCommand {
    fn from(val: Cli) -> Self {
        match val.command {
            PluginSubCommands::RsExample { command } => command,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_viewlog_subcommand() {
        // Arrange
        let args = ["bin", "rs-example", "viewlog"];

        // Act
        let cli = Cli::parse_from(args);
        let cmd: PluginCommand = cli.into();

        // Assert
        assert!(matches!(cmd, PluginCommand::Viewlog));
    }
}
