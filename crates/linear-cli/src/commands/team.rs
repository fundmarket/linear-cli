use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

const LIST_HELP: &str = r##"Prints a connection; see `linear help` for paging. Use `id` where a command
takes a team ID, and `key` for --team (matched ignoring case, so eng works
for ENG).

Examples:
  linear team list
  linear team list | jq -r '.nodes[] | "\(.key) \(.name)"'
"##;

const SHOW_HELP: &str = r##"Examples:
  linear team show ENG
  linear team show <team-id>
"##;

#[derive(Debug, Subcommand)]
pub enum TeamCommand {
    /// List teams
    #[command(mut_arg("limit", default_limit("100")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        #[command(flatten)]
        page: Paging,
    },
    /// Show team details
    #[command(after_long_help = SHOW_HELP)]
    Show {
        /// Team ID or key
        id: String,
    },
}

impl TeamCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } | Self::Show { .. } => false,
        }
    }
}

pub async fn run(command: &TeamCommand, client: &LinearClient) -> Result<()> {
    match command {
        TeamCommand::List { page } => list(client, page.page_args()).await,
        TeamCommand::Show { id } => show(client, id).await,
    }
}

async fn list(client: &LinearClient, page: PageArgs) -> Result<()> {
    let connection = client.teams(page).await?;
    print_json(&connection)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let team = client.team(id).await?;
    print_json(&team)?;
    Ok(())
}
