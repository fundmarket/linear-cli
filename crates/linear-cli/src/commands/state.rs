use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

#[derive(Debug, Subcommand)]
pub enum StateCommand {
    /// List workflow states, ordered by team and position within the page
    #[command(mut_arg("limit", default_limit("100")))]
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
        #[command(flatten)]
        page: Paging,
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
            page,
        } => list(client, team, name, state_type, page.page_args()).await,
    }
}

async fn list(
    client: &LinearClient,
    team: &Option<String>,
    name: &Option<String>,
    state_type: &Option<String>,
    page: PageArgs,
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

    let mut connection = client.workflow_states(filter_value, page).await?;
    connection.nodes.sort_by(|a, b| {
        a.team
            .key
            .cmp(&b.team.key)
            .then(a.position.total_cmp(&b.position))
    });
    print_json(&connection)?;
    Ok(())
}
