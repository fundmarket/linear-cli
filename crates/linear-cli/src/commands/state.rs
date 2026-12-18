use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum StateCommand {
    /// List workflow states, ordered by team and position
    List {
        /// Filter by team key
        #[arg(long)]
        team: Option<String>,
        /// Filter by state name (exact, case-insensitive)
        #[arg(long)]
        name: Option<String>,
        /// Filter by state type
        #[arg(
            long = "type",
            value_parser = ["triage", "backlog", "unstarted", "started", "completed", "canceled"],
        )]
        state_type: Option<String>,
        /// Maximum number of results
        #[arg(long, default_value = "100")]
        limit: i32,
    },
}

impl StateCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
        }
    }
}

pub async fn run(command: &StateCommand, client: &LinearClient) -> Result<()> {
    match command {
        StateCommand::List {
            team,
            name,
            state_type,
            limit,
        } => list(client, team, name, state_type, *limit).await,
    }
}

async fn list(
    client: &LinearClient,
    team: &Option<String>,
    name: &Option<String>,
    state_type: &Option<String>,
    limit: i32,
) -> Result<()> {
    let mut filter = serde_json::Map::new();

    if let Some(key) = team {
        filter.insert(
            "team".into(),
            serde_json::json!({ "key": { "eqIgnoreCase": key } }),
        );
    }
    if let Some(name) = name {
        filter.insert("name".into(), serde_json::json!({ "eqIgnoreCase": name }));
    }
    if let Some(state_type) = state_type {
        filter.insert("type".into(), serde_json::json!({ "eq": state_type }));
    }

    let filter_value = if filter.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(filter))
    };

    let mut states = client
        .workflow_states(filter_value, Some(limit))
        .await?
        .nodes;
    states.sort_by(|a, b| {
        a.team
            .key
            .cmp(&b.team.key)
            .then(a.position.total_cmp(&b.position))
    });
    print_json(&states)?;
    Ok(())
}
