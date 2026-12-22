use crate::commands::resolve_team_id;
use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Context;
use anyhow::Result;
use clap::ArgGroup;
use clap::Subcommand;
use linear_api::Connection;
use linear_api::IssueTemplate;
use linear_api::LinearClient;
use linear_api::PageArgs;
use linear_api::PageInfo;
use linear_api::TemplateCreateInput;
use linear_api::TemplateUpdateInput;

const LIST_HELP: &str = r##"Without --team, lists all templates you can access. --after and --before
require --team. Without --team, the output has no cursors and hasNextPage
says whether --limit cut off any templates: raise --limit (up to 250) to see
more.

Examples:
  linear template list
  linear template list --team ENG
"##;

const SHOW_HELP: &str = r##"Examples:
  linear template show <template-id>
"##;

const CREATE_HELP: &str = r###"Prints the created template. --template-data is a JSON object of issue
fields to pre-fill (title, description, priority, assignee, state, labels,
estimate, etc.).

Examples:
  linear template create --name "Bug Report" --team ENG
  linear template create --name "Feature Request" --team ENG \
    --description "Standard template for new features" \
    --template-data '{"priority":3,"description":"## Summary\n\n## Acceptance criteria\n"}'
"###;

const UPDATE_HELP: &str = r##"Prints the updated template. At least one option is required; options not
passed are left unchanged.

Examples:
  linear template update <template-id> --name "Revised Bug Report"
  linear template update <template-id> --template-data '{"priority":1}'
"##;

const DELETE_HELP: &str = r##"Prints the templateDelete payload: { entityId, lastSyncId, success }.

Examples:
  linear template delete <template-id>
"##;

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
    /// List issue templates
    ///
    /// Only templates of one team can be paged; without --team, results past
    /// --limit are dropped.
    #[command(
        mut_arg("limit", default_limit("50")),
        group = ArgGroup::new("cursor").args(["after", "before"]).requires("team"),
    )]
    #[command(after_long_help = LIST_HELP)]
    List {
        /// Filter by team key (e.g. ENG)
        #[arg(long)]
        team: Option<String>,
        #[command(flatten)]
        page: Paging,
    },
    /// Show template details
    #[command(after_long_help = SHOW_HELP)]
    Show {
        /// Template ID
        id: String,
    },
    /// Create a new template
    #[command(after_long_help = CREATE_HELP)]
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
    #[command(group = ArgGroup::new("changes").args(["name", "description", "template_data"]).multiple(true).required(true))]
    #[command(after_long_help = UPDATE_HELP)]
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
    #[command(after_long_help = DELETE_HELP)]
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
        TemplateCommand::List { team, page } => {
            list(client, team.as_deref(), page.page_args()).await
        }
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

async fn list(client: &LinearClient, team: Option<&str>, page: PageArgs) -> Result<()> {
    let connection: Connection<IssueTemplate> = match team {
        Some(key) => {
            let team_id = resolve_team_id(client, key).await?;
            client.team_templates(&team_id, page).await?
        }
        None => {
            let limit = page.first.map_or(usize::MAX, |first| first as usize);
            first_page(client.templates().await?, limit)
        }
    };
    print_json(&connection)?;
    Ok(())
}

/// The first `limit` nodes of an unpaginated list, as a connection without
/// cursors.
fn first_page<T>(mut nodes: Vec<T>, limit: usize) -> Connection<T> {
    let has_next_page = nodes.len() > limit;
    nodes.truncate(limit);
    Connection {
        nodes,
        page_info: PageInfo {
            has_next_page,
            end_cursor: None,
            has_previous_page: false,
            start_cursor: None,
        },
    }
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
    let payload = client.delete_template(id).await?;
    print_json(&payload)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::Parser;

    fn parse_list(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(
            ["linear", "template", "list"]
                .into_iter()
                .chain(args.iter().copied()),
        )
    }

    #[test]
    fn update_requires_a_change() {
        let update = |args: &[&str]| {
            let argv = ["linear", "template", "update", "template-id"];
            Cli::try_parse_from(argv.into_iter().chain(args.iter().copied())).map(|_| ())
        };
        assert!(update(&[]).is_err());
        assert!(update(&["--name", "N"]).is_ok());
        assert!(update(&["--description", "D"]).is_ok());
        assert!(update(&["--template-data", "{}"]).is_ok());
        assert!(update(&["--name", "N", "--description", "D", "--template-data", "{}"]).is_ok());
    }

    #[test]
    fn first_page_reports_dropped_nodes() {
        let page = first_page(vec![1, 2, 3], 2);
        assert_eq!(page.nodes, [1, 2]);
        assert!(page.page_info.has_next_page);
        assert_eq!(page.page_info.end_cursor, None);
        assert!(!page.page_info.has_previous_page);
        assert_eq!(page.page_info.start_cursor, None);
    }

    #[test]
    fn first_page_without_dropped_nodes_is_the_last() {
        let page = first_page(vec![1, 2], 2);
        assert_eq!(page.nodes, [1, 2]);
        assert!(!page.page_info.has_next_page);
    }

    #[test]
    fn cursors_require_team() {
        assert!(parse_list(&["--after", "abc"]).is_err());
        assert!(parse_list(&["--before", "abc"]).is_err());
        assert!(parse_list(&["--team", "ENG", "--after", "abc"]).is_ok());
        assert!(parse_list(&["--team", "ENG", "--before", "abc"]).is_ok());
        assert!(parse_list(&["--limit", "5"]).is_ok());
    }
}
