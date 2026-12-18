use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;

#[derive(Debug, Subcommand)]
pub enum LabelCommand {
    /// List labels
    #[command(mut_arg("limit", default_limit("100")))]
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
    let filter = team
        .as_ref()
        .map(|key| serde_json::json!({ "team": { "key": { "eqIgnoreCase": key } } }));

    let connection = client.labels(filter, page).await?;
    print_json(&connection)?;
    Ok(())
}
