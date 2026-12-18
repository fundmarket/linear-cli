use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum CycleCommand {
    /// List cycles
    List {
        /// Filter by team key
        #[arg(long)]
        team: Option<String>,
        /// Show only active cycles
        #[arg(long)]
        active: bool,
        /// Maximum number of results
        #[arg(long, default_value = "20")]
        limit: i32,
    },
    /// Show cycle details
    Show {
        /// Cycle ID
        id: String,
    },
}

impl CycleCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } | Self::Show { .. } => false,
        }
    }
}

pub async fn run(command: &CycleCommand, client: &LinearClient) -> Result<()> {
    match command {
        CycleCommand::List {
            team,
            active,
            limit,
        } => list(client, team, *active, *limit).await,
        CycleCommand::Show { id } => show(client, id).await,
    }
}

async fn list(
    client: &LinearClient,
    team: &Option<String>,
    active: bool,
    limit: i32,
) -> Result<()> {
    let mut filter = serde_json::Map::new();

    if let Some(key) = team {
        filter.insert(
            "team".into(),
            serde_json::json!({ "key": { "eqIgnoreCase": key } }),
        );
    }
    if active {
        filter.insert("isActive".into(), serde_json::json!({ "eq": true }));
    }

    let filter_value = if filter.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(filter))
    };

    let connection = client.cycles(filter_value, Some(limit)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let cycle = client.cycle(id).await?;
    print_json(&cycle)?;
    Ok(())
}
