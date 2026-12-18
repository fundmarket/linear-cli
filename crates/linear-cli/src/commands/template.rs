use crate::output::print_json;
use anyhow::Context;
use anyhow::Result;
use clap::Subcommand;
use linear_api::IssueTemplate;
use linear_api::LinearClient;
use linear_api::TemplateCreateInput;
use linear_api::TemplateUpdateInput;

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
    /// List issue templates
    List {
        /// Filter by team key (e.g. ENG)
        #[arg(long)]
        team: Option<String>,
        /// Maximum number of results
        #[arg(long, default_value = "50")]
        limit: i32,
    },
    /// Show template details
    Show {
        /// Template ID
        id: String,
    },
    /// Create a new template
    Create {
        /// Template name
        #[arg(long)]
        name: String,
        /// Template type
        #[arg(long = "type", default_value = "issue")]
        template_type: String,
        /// Team key (e.g. ENG); omit for a global template
        #[arg(long)]
        team: Option<String>,
        /// Description
        #[arg(long)]
        description: Option<String>,
        /// Template data as JSON (issue fields, e.g. '{"title":"Bug: ","priority":2}')
        #[arg(long, default_value = "{}")]
        template_data: String,
    },
    /// Update an existing template
    Update {
        /// Template ID
        id: String,
        /// New name
        #[arg(long)]
        name: Option<String>,
        /// New description
        #[arg(long)]
        description: Option<String>,
        /// New template data as JSON
        #[arg(long)]
        template_data: Option<String>,
    },
    /// Delete a template
    Delete {
        /// Template ID
        id: String,
    },
}

impl TemplateCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } | Self::Show { .. } => false,
            Self::Create { .. } | Self::Update { .. } | Self::Delete { .. } => true,
        }
    }
}

pub async fn run(command: &TemplateCommand, client: &LinearClient) -> Result<()> {
    match command {
        TemplateCommand::List { team, limit } => list(client, team.as_deref(), *limit).await,
        TemplateCommand::Show { id } => show(client, id).await,
        TemplateCommand::Create {
            name,
            template_type,
            team,
            description,
            template_data,
        } => {
            create(
                client,
                name,
                template_type,
                team.as_deref(),
                description.as_deref(),
                template_data,
            )
            .await
        }
        TemplateCommand::Update {
            id,
            name,
            description,
            template_data,
        } => {
            update(
                client,
                id,
                name.as_deref(),
                description.as_deref(),
                template_data.as_deref(),
            )
            .await
        }
        TemplateCommand::Delete { id } => delete(client, id).await,
    }
}

async fn list(client: &LinearClient, team: Option<&str>, limit: i32) -> Result<()> {
    let templates: Vec<IssueTemplate> = match team {
        Some(key) => {
            let team_id = resolve_team_id(client, key).await?;
            client.team_templates(&team_id, Some(limit)).await?.nodes
        }
        None => {
            let mut all = client.templates().await?;
            all.truncate(limit.max(0) as usize);
            all
        }
    };
    print_json(&templates)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str) -> Result<()> {
    let template = client.template(id).await?;
    print_json(&template)?;
    Ok(())
}

async fn create(
    client: &LinearClient,
    name: &str,
    template_type: &str,
    team: Option<&str>,
    description: Option<&str>,
    template_data: &str,
) -> Result<()> {
    let team_id = match team {
        Some(key) => Some(resolve_team_id(client, key).await?),
        None => None,
    };

    let data: serde_json::Value =
        serde_json::from_str(template_data).context("--template-data must be valid JSON")?;

    let input = TemplateCreateInput {
        name: name.to_owned(),
        template_type: template_type.to_owned(),
        template_data: data,
        description: description.map(String::from),
        team_id,
    };

    let template = client.create_template(input).await?;
    print_json(&template)?;
    Ok(())
}

async fn update(
    client: &LinearClient,
    id: &str,
    name: Option<&str>,
    description: Option<&str>,
    template_data: Option<&str>,
) -> Result<()> {
    let data = template_data
        .map(|s| serde_json::from_str(s).context("--template-data must be valid JSON"))
        .transpose()?;

    let input = TemplateUpdateInput {
        name: name.map(String::from),
        description: description.map(String::from),
        template_data: data,
    };

    let template = client.update_template(id, input).await?;
    print_json(&template)?;
    Ok(())
}

async fn delete(client: &LinearClient, id: &str) -> Result<()> {
    let success = client.delete_template(id).await?;
    print_json(&serde_json::json!({ "success": success }))?;
    Ok(())
}

async fn resolve_team_id(client: &LinearClient, key: &str) -> Result<String> {
    let response: serde_json::Value = client
        .execute(
            "query Teams { teams { nodes { id key } } }",
            serde_json::Value::Null,
        )
        .await
        .context("failed to fetch teams")?;

    response["teams"]["nodes"]
        .as_array()
        .context("invalid teams response")?
        .iter()
        .find(|t| t["key"].as_str() == Some(key))
        .context(format!("team with key '{key}' not found"))?["id"]
        .as_str()
        .context("invalid team ID")
        .map(String::from)
}
