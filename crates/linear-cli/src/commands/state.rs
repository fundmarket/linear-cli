use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

const LIST_HELP: &str = r##"Each state has id, name, type, color, description, position and team. Use
the id for `issue create --state` and `issue update --state`. State names
are per team, so pass --team when looking up a single state. --name and
--type combine with --team (AND). Prints a connection; see `linear help`
for paging.

Examples:
  linear state list --team ENG
  linear state list --team ENG --name "In Review" | jq -r '.nodes[0].id'
  linear state list --team ENG --type completed
"##;

#[derive(Debug, Subcommand)]
pub enum StateCommand {
    /// List workflow states, ordered by team and position within the page
    #[command(mut_arg("limit", default_limit("100")))]
    #[command(after_long_help = LIST_HELP)]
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
            value_parser = [
                "triage", "backlog", "unstarted", "started", "completed", "canceled", "duplicate",
            ],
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
    let filter = list_filter(team, name, state_type);
    let mut connection = client.workflow_states(filter, page).await?;
    connection.nodes.sort_by(|a, b| {
        a.team
            .key
            .cmp(&b.team.key)
            .then(a.position.total_cmp(&b.position))
    });
    print_json(&connection)?;
    Ok(())
}

/// The `WorkflowStateFilter` for `state list`, or `None` when no filter flag
/// is given.
fn list_filter(
    team: &Option<String>,
    name: &Option<String>,
    state_type: &Option<String>,
) -> Option<serde_json::Value> {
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

    if filter.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(filter))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::Parser;
    use serde_json::json;

    fn some(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn type_accepts_every_workflow_state_type() {
        let parse = |state_type| {
            Cli::try_parse_from(["linear", "state", "list", "--type", state_type]).map(|_| ())
        };
        for state_type in [
            "triage",
            "backlog",
            "unstarted",
            "started",
            "completed",
            "canceled",
            "duplicate",
        ] {
            assert!(parse(state_type).is_ok(), "{state_type}");
        }
        assert!(parse("done").is_err());
    }

    #[test]
    fn no_flags_give_no_filter() {
        assert_eq!(list_filter(&None, &None, &None), None);
    }

    #[test]
    fn team_matches_key_ignoring_case() {
        assert_eq!(
            list_filter(&some("eng"), &None, &None),
            Some(json!({ "team": { "key": { "eqIgnoreCase": "eng" } } }))
        );
    }

    #[test]
    fn name_matches_ignoring_case() {
        assert_eq!(
            list_filter(&None, &some("in progress"), &None),
            Some(json!({ "name": { "eqIgnoreCase": "in progress" } }))
        );
    }

    #[test]
    fn type_matches_exactly() {
        assert_eq!(
            list_filter(&None, &None, &some("started")),
            Some(json!({ "type": { "eq": "started" } }))
        );
    }

    #[test]
    fn all_flags_combine() {
        assert_eq!(
            list_filter(&some("ENG"), &some("Done"), &some("completed")),
            Some(json!({
                "team": { "key": { "eqIgnoreCase": "ENG" } },
                "name": { "eqIgnoreCase": "Done" },
                "type": { "eq": "completed" },
            }))
        );
    }
}
