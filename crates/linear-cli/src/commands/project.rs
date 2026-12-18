use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// List projects
    #[command(mut_arg("limit", default_limit("50")))]
    List {
        #[command(flatten)]
        page: Paging,
    },
    /// Show project details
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
