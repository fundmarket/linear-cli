use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

const LIST_HELP: &str = r##"Prints a connection; see `linear help` for paging.

Examples:
  linear project list
  linear project list --limit 20 | jq -r '.nodes[] | "\(.id) \(.name)"'
"##;

const SHOW_HELP: &str = r##"Examples:
  linear project show <project-id>
"##;

#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// List projects
    #[command(mut_arg("limit", default_limit("50")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        #[command(flatten)]
        page: Paging,
    },
    /// Show project details
    #[command(after_long_help = SHOW_HELP)]
    Show {
        /// Project ID or slug
        id: String,
    },
}

impl ProjectCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } | Self::Show { .. } => false,
        }
    }
}

pub async fn run(command: &ProjectCommand, client: &LinearClient) -> Result<()> {
    match command {
        ProjectCommand::List { page } => list(client, page.page_args()).await,
        ProjectCommand::Show { id } => show(client, id).await,
    }
}

async fn list(client: &LinearClient, page: PageArgs) -> Result<()> {
    let connection = client.projects(None, page).await?;
    print_json(&connection)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let project = client.project(id).await?;
    print_json(&project)?;
    Ok(())
}
