use crate::output::print_json;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum CommentCommand {
    /// List comments on an issue
    List {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        /// Maximum number of results
        #[arg(long, default_value = "50")]
        limit: i32,
    },
    /// Add a comment to an issue
    Create {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        /// Comment body (markdown)
        #[arg(long)]
        body: String,
    },
}

impl CommentCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
            Self::Create { .. } => true,
        }
    }
}

pub async fn run(command: &CommentCommand, client: &LinearClient) -> Result<()> {
    match command {
        CommentCommand::List { issue, limit } => list(client, issue, *limit).await,
        CommentCommand::Create { issue, body } => create(client, issue, body).await,
    }
}

async fn list(client: &LinearClient, issue: &str, limit: i32) -> Result<()> {
    let connection = client.issue_comments(issue, Some(limit)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

async fn create(client: &LinearClient, issue: &str, body: &str) -> Result<()> {
    let comment = client.create_comment(issue, body).await?;
    print_json(&comment)?;
    Ok(())
}
