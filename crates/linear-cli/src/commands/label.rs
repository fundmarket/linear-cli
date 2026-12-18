use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum LabelCommand {
    /// List labels
    List {
        /// Filter by team key
        #[arg(long)]
        team: Option<String>,
        /// Maximum number of results
        #[arg(long, default_value = "100")]
        limit: i32,
    },
}

impl LabelCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
        }
    }
}

pub async fn run(command: &LabelCommand, client: &LinearClient) -> Result<()> {
    match command {
        LabelCommand::List { team, limit } => list(client, team, *limit).await,
    }
}

async fn list(client: &LinearClient, team: &Option<String>, limit: i32) -> Result<()> {
    let filter = team
        .as_ref()
        .map(|key| serde_json::json!({ "team": { "key": { "eqIgnoreCase": key } } }));

    let connection = client.labels(filter, Some(limit)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}
