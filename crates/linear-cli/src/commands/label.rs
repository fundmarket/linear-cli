use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

const LIST_HELP: &str = r##"Prints a connection; see `linear help` for paging. Use the id for
`issue create --labels` and the `issue update` label flags.

Examples:
  linear label list
  linear label list --team ENG | jq -r '.nodes[] | select(.name == "bug") | .id'
"##;

#[derive(Debug, Subcommand)]
pub enum LabelCommand {
    /// List labels
    #[command(mut_arg("limit", default_limit("100")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        /// Filter by team key
        #[arg(long)]
        team: Option<String>,
        #[command(flatten)]
        page: Paging,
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
        LabelCommand::List { team, page } => list(client, team, page.page_args()).await,
    }
}

async fn list(client: &LinearClient, team: &Option<String>, page: PageArgs) -> Result<()> {
    let connection = client.labels(list_filter(team), page).await?;
    print_json(&connection)?;
    Ok(())
}

/// The `IssueLabelFilter` for `label list`, or `None` when no filter flag is given.
fn list_filter(team: &Option<String>) -> Option<serde_json::Value> {
    team.as_ref()
        .map(|key| serde_json::json!({ "team": { "key": { "eqIgnoreCase": key } } }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_flags_give_no_filter() {
        assert_eq!(list_filter(&None), None);
    }

    #[test]
    fn team_matches_key_ignoring_case() {
        assert_eq!(
            list_filter(&Some("eng".to_owned())),
            Some(json!({ "team": { "key": { "eqIgnoreCase": "eng" } } }))
        );
    }
}
