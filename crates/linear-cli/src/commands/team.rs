use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum TeamCommand {
    /// List teams
    List,
    /// Show team details
    Show {
        /// Team ID or key
        id: String,
    },
}

impl TeamCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List | Self::Show { .. } => false,
        }
    }
}

pub async fn run(command: &TeamCommand, client: &LinearClient) -> Result<()> {
    match command {
        TeamCommand::List => list(client).await,
        TeamCommand::Show { id } => show(client, id).await,
    }
}

async fn list(client: &LinearClient) -> Result<()> {
    let connection = client.teams(Some(100)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let team = client.team(id).await?;
    print_json(&team)?;
    Ok(())
}
