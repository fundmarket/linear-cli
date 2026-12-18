mod cli;
mod commands;
mod config;
mod output;
mod paging;
mod readonly;

use crate::cli::Cli;
use crate::cli::Command;
use crate::config::Config;
use anyhow::Result;
use anyhow::bail;
use clap::Parser;
use linear_api::LinearClient;

/// Release version, set from the tag name in tag builds; `dev` otherwise.
const VERSION: &str = match option_env!("BUILD_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => "dev",
};

/// Git commit hash this binary was built from, set by `build.rs`.
const GIT_HASH: &str = env!("BUILD_GIT_HASH");

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Command::Auth { command } = &cli.command {
        return commands::auth::run(command).await;
    }

    if let Command::Version = &cli.command {
        println!("{VERSION} ({GIT_HASH})");
        return Ok(());
    }

    if readonly::read_only_mode()? && cli.command.is_write() {
        bail!("this command is not available in read-only mode (LINEAR_READONLY=1)");
    }

    let config = Config::load()?;
    let credential = config.resolve_credential()?;
    let client = LinearClient::new(&credential)?;

    match &cli.command {
        Command::Me => commands::me::run(&client).await,
        Command::Issue { command } => commands::issue::run(command, &client).await,
        Command::Project { command } => commands::project::run(command, &client).await,
        Command::Team { command } => commands::team::run(command, &client).await,
        Command::Cycle { command } => commands::cycle::run(command, &client).await,
        Command::Comment { command } => commands::comment::run(command, &client).await,
        Command::Label { command } => commands::label::run(command, &client).await,
        Command::State { command } => commands::state::run(command, &client).await,
        Command::Template { command } => commands::template::run(command, &client).await,
        Command::User { command } => commands::user::run(command, &client).await,
        Command::Auth { .. } | Command::Version => unreachable!(),
    }
}
