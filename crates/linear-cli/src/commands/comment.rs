use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

#[derive(Debug, Subcommand)]
pub enum CommentCommand {
    /// List comments on an issue
    #[command(mut_arg("limit", default_limit("50")))]
    List {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        #[command(flatten)]
        page: Paging,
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
        CommentCommand::List { issue, page } => list(client, issue, page.page_args()).await,
        CommentCommand::Create { issue, body } => create(client, issue, body).await,
    }
}

async fn list(client: &LinearClient, issue: &str, page: PageArgs) -> Result<()> {
    let connection = client.issue_comments(issue, page).await?;
    print_json(&connection)?;
    Ok(())
}

async fn create(client: &LinearClient, issue: &str, body: &str) -> Result<()> {
    let comment = client.create_comment(issue, body).await?;
    print_json(&comment)?;
    Ok(())
}
