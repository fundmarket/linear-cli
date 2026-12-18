use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// List projects
    List {
        /// Maximum number of results
        #[arg(long, default_value = "50")]
        limit: i32,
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
        ProjectCommand::List { limit } => list(client, *limit).await,
        ProjectCommand::Show { id } => show(client, id).await,
    }
}

async fn list(client: &LinearClient, limit: i32) -> Result<()> {
    let connection = client.projects(None, Some(limit)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let project = client.project(id).await?;
    print_json(&project)?;
    Ok(())
}
