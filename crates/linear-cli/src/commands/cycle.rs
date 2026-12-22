use crate::commands::non_empty_filter;
use crate::commands::team_filter;
use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

const LIST_HELP: &str = r##"Prints a connection; see `linear help` for paging.

Examples:
  linear cycle list --team ENG
  linear cycle list --team ENG --active
"##;

const SHOW_HELP: &str = r##"Examples:
  linear cycle show <cycle-id>
"##;

#[derive(Debug, Subcommand)]
pub enum CycleCommand {
    /// List cycles
    #[command(mut_arg("limit", default_limit("20")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        /// Filter by team key
        #[arg(long)]
        team: Option<String>,
        /// Show only active cycles
        #[arg(long)]
        active: bool,
        #[command(flatten)]
        page: Paging,
    },
    /// Show cycle details
    #[command(after_long_help = SHOW_HELP)]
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
        CycleCommand::List { team, active, page } => {
            list(client, team.as_deref(), *active, page.page_args()).await
        }
        CycleCommand::Show { id } => show(client, id).await,
    }
}

async fn list(
    client: &LinearClient,
    team: Option<&str>,
    active: bool,
    page: PageArgs,
) -> Result<()> {
    let connection = client.cycles(list_filter(team, active), page).await?;
    print_json(&connection)?;
    Ok(())
}

/// The `CycleFilter` for `cycle list`, or `None` when no filter flag is given.
fn list_filter(team: Option<&str>, active: bool) -> Option<serde_json::Value> {
    let mut filter = serde_json::Map::new();

    if let Some(key) = team {
        filter.insert("team".into(), team_filter(key));
    }
    if active {
        filter.insert("isActive".into(), serde_json::json!({ "eq": true }));
    }

    non_empty_filter(filter)
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let cycle = client.cycle(id).await?;
    print_json(&cycle)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_flags_give_no_filter() {
        assert_eq!(list_filter(None, false), None);
    }

    #[test]
    fn team_matches_key_ignoring_case() {
        assert_eq!(
            list_filter(Some("eng"), false),
            Some(json!({ "team": { "key": { "eqIgnoreCase": "eng" } } }))
        );
    }

    #[test]
    fn active_matches_active_cycles() {
        assert_eq!(
            list_filter(None, true),
            Some(json!({ "isActive": { "eq": true } }))
        );
    }

    #[test]
    fn all_flags_combine() {
        assert_eq!(
            list_filter(Some("ENG"), true),
            Some(json!({
                "team": { "key": { "eqIgnoreCase": "ENG" } },
                "isActive": { "eq": true },
            }))
        );
    }
}
