use crate::output::print_json;
use anyhow::Result;
use clap::ArgGroup;
use clap::Subcommand;
use clap::ValueEnum;
use linear_api::IssueRelationCreateInput;
use linear_api::IssueRelationType;
use linear_api::IssueRelationUpdateInput;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum RelationCommand {
    /// List an issue's relations: `relations` where it is `issue`, and
    /// `inverseRelations` where it is `relatedIssue`
    ///
    /// Each list holds at most 250 relations; `pageInfo.hasNextPage` shows
    /// whether there are more.
    List {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
    },
    /// Add a relation from an issue to a related issue, e.g. `ENG-1 blocks ENG-2`
    Add {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        /// How the issue relates to the related issue
        #[arg(value_name = "TYPE")]
        relation_type: RelationType,
        /// Related issue ID or identifier (e.g. ENG-456)
        related_issue: String,
    },
    /// Change a relation's type or issues, keeping its ID
    #[command(group = ArgGroup::new("changes").args(["relation_type", "issue", "related_issue"]).multiple(true).required(true))]
    Update {
        /// Relation ID, as printed by `list`
        id: String,
        /// New type of the relation from the issue to the related issue
        #[arg(long = "type", value_name = "TYPE")]
        relation_type: Option<RelationType>,
        /// New issue ID or identifier (e.g. ENG-123)
        #[arg(long)]
        issue: Option<String>,
        /// New related issue ID or identifier (e.g. ENG-456)
        #[arg(long)]
        related_issue: Option<String>,
    },
    /// Remove a relation by its ID, as printed by `list`
    Remove {
        /// Relation ID
        id: String,
    },
}

/// The type of a relation from `issue` to `relatedIssue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RelationType {
    /// The issue blocks the related issue
    Blocks,
    /// The issue is a duplicate of the related issue
    Duplicate,
    /// The issues are related
    Related,
    /// The issues are similar
    Similar,
}

impl From<RelationType> for IssueRelationType {
    fn from(relation_type: RelationType) -> Self {
        match relation_type {
            RelationType::Blocks => Self::Blocks,
            RelationType::Duplicate => Self::Duplicate,
            RelationType::Related => Self::Related,
            RelationType::Similar => Self::Similar,
        }
    }
}

impl RelationCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
            Self::Add { .. } | Self::Update { .. } | Self::Remove { .. } => true,
        }
    }
}

pub async fn run(command: &RelationCommand, client: &LinearClient) -> Result<()> {
    match command {
        RelationCommand::List { id } => list(client, id).await,
        RelationCommand::Add {
            issue,
            relation_type,
            related_issue,
        } => add(client, issue, *relation_type, related_issue).await,
        RelationCommand::Update {
            id,
            relation_type,
            issue,
            related_issue,
        } => {
            let input = IssueRelationUpdateInput {
                issue_id: issue.clone(),
                related_issue_id: related_issue.clone(),
                relation_type: relation_type.map(Into::into),
            };
            update(client, id, input).await
        }
        RelationCommand::Remove { id } => remove(client, id).await,
    }
}

async fn list(client: &LinearClient, id: &str) -> Result<()> {
    let relations = client.issue_relations(id).await?;
    print_json(&relations)?;
    Ok(())
}

async fn add(
    client: &LinearClient,
    issue: &str,
    relation_type: RelationType,
    related_issue: &str,
) -> Result<()> {
    let relation = client
        .create_issue_relation(IssueRelationCreateInput {
            issue_id: issue.to_owned(),
            related_issue_id: related_issue.to_owned(),
            relation_type: relation_type.into(),
        })
        .await?;
    print_json(&relation)?;
    Ok(())
}

async fn update(client: &LinearClient, id: &str, input: IssueRelationUpdateInput) -> Result<()> {
    let relation = client.update_issue_relation(id, input).await?;
    print_json(&relation)?;
    Ok(())
}

async fn remove(client: &LinearClient, id: &str) -> Result<()> {
    let payload = client.delete_issue_relation(id).await?;
    print_json(&payload)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::Parser;

    fn parse_update(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(
            ["linear", "issue", "relation", "update", "relation-id"]
                .into_iter()
                .chain(args.iter().copied()),
        )
    }

    #[test]
    fn update_requires_a_change() {
        assert!(parse_update(&[]).is_err());
        assert!(parse_update(&["--type", "blocks"]).is_ok());
        assert!(parse_update(&["--issue", "ENG-1"]).is_ok());
        assert!(parse_update(&["--related-issue", "ENG-2"]).is_ok());
        assert!(
            parse_update(&[
                "--type",
                "related",
                "--issue",
                "ENG-1",
                "--related-issue",
                "ENG-2"
            ])
            .is_ok()
        );
    }

    #[test]
    fn update_rejects_types_outside_the_api() {
        assert!(parse_update(&["--type", "blocked-by"]).is_err());
    }

    #[test]
    fn relation_types_are_named_as_in_the_api() {
        for relation_type in RelationType::value_variants() {
            let name = relation_type.to_possible_value().unwrap();
            let api_name = serde_json::to_value(IssueRelationType::from(*relation_type)).unwrap();
            assert_eq!(name.get_name(), api_name, "{relation_type:?}");
        }
    }
}
