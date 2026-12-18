use crate::output::print_json;
use anyhow::Result;
use anyhow::bail;
use clap::Subcommand;
use clap::ValueEnum;
use linear_api::IssueRelation;
use linear_api::IssueRelationCreateInput;
use linear_api::IssueRelationType;
use linear_api::LinearClient;
use linear_api::types::relation::RelatedIssueSummary;
use serde::Serialize;

#[derive(Debug, Subcommand)]
pub enum RelationCommand {
    /// List an issue's relations (in both directions)
    List {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
    },
    /// Add a relation, e.g. `ENG-123 blocked-by ENG-456`
    Add {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
        /// How the issue relates to the other issue
        kind: RelationKind,
        /// Other issue ID or identifier (e.g. ENG-456)
        other: String,
    },
    /// Remove a relation, e.g. `ENG-123 blocked-by ENG-456`
    Remove {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
        /// How the issue relates to the other issue
        kind: RelationKind,
        /// Other issue ID or identifier (e.g. ENG-456)
        other: String,
    },
}

/// A relation as seen from one issue's perspective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RelationKind {
    /// The issue blocks the other issue
    Blocks,
    /// The issue is blocked by the other issue
    BlockedBy,
    /// The issues are related
    Related,
    /// The issue is a duplicate of the other issue
    DuplicateOf,
    /// The other issue is a duplicate of this issue
    DuplicatedBy,
    /// The issues are similar
    Similar,
}

impl RelationKind {
    /// The stored relation type, and whether this issue is the relation's
    /// target (`relatedIssue`) rather than its source (`issue`).
    fn to_api(self) -> (IssueRelationType, bool) {
        match self {
            Self::Blocks => (IssueRelationType::Blocks, false),
            Self::BlockedBy => (IssueRelationType::Blocks, true),
            Self::Related => (IssueRelationType::Related, false),
            Self::DuplicateOf => (IssueRelationType::Duplicate, false),
            Self::DuplicatedBy => (IssueRelationType::Duplicate, true),
            Self::Similar => (IssueRelationType::Similar, false),
        }
    }

    fn from_api(relation_type: &str, inverse: bool) -> Option<Self> {
        Some(match (relation_type, inverse) {
            ("blocks", false) => Self::Blocks,
            ("blocks", true) => Self::BlockedBy,
            ("related", _) => Self::Related,
            ("duplicate", false) => Self::DuplicateOf,
            ("duplicate", true) => Self::DuplicatedBy,
            ("similar", _) => Self::Similar,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Blocks => "blocks",
            Self::BlockedBy => "blocked-by",
            Self::Related => "related",
            Self::DuplicateOf => "duplicate-of",
            Self::DuplicatedBy => "duplicated-by",
            Self::Similar => "similar",
        }
    }
}

/// A relation viewed from one issue: `<this issue> <type> <issue>`.
#[derive(Debug, Serialize)]
struct RelationView {
    id: String,
    #[serde(rename = "type")]
    relation_type: String,
    issue: RelatedIssueSummary,
    #[serde(skip)]
    kind: Option<RelationKind>,
}

impl RelationView {
    fn new(relation: IssueRelation, inverse: bool) -> Self {
        let kind = RelationKind::from_api(&relation.relation_type, inverse);
        let relation_type = match kind {
            Some(kind) => kind.name().to_owned(),
            None => relation.relation_type,
        };
        let issue = if inverse {
            relation.issue
        } else {
            relation.related_issue
        };
        Self {
            id: relation.id,
            relation_type,
            issue,
            kind,
        }
    }
}

impl RelationCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
            Self::Add { .. } | Self::Remove { .. } => true,
        }
    }
}

pub async fn run(command: &RelationCommand, client: &LinearClient) -> Result<()> {
    match command {
        RelationCommand::List { id } => list(client, id).await,
        RelationCommand::Add { id, kind, other } => add(client, id, *kind, other).await,
        RelationCommand::Remove { id, kind, other } => remove(client, id, *kind, other).await,
    }
}

async fn fetch_views(client: &LinearClient, id: &str) -> Result<Vec<RelationView>> {
    let relations = client.issue_relations(id).await?;
    let outgoing = relations
        .relations
        .into_iter()
        .map(|r| RelationView::new(r, false));
    let incoming = relations
        .inverse_relations
        .into_iter()
        .map(|r| RelationView::new(r, true));
    Ok(outgoing.chain(incoming).collect())
}

async fn list(client: &LinearClient, id: &str) -> Result<()> {
    let views = fetch_views(client, id).await?;
    print_json(&views)?;
    Ok(())
}

async fn add(client: &LinearClient, id: &str, kind: RelationKind, other: &str) -> Result<()> {
    let (relation_type, inverse) = kind.to_api();
    let (issue_id, related_issue_id) = if inverse { (other, id) } else { (id, other) };
    let relation = client
        .create_issue_relation(IssueRelationCreateInput {
            issue_id: issue_id.to_owned(),
            related_issue_id: related_issue_id.to_owned(),
            relation_type,
        })
        .await?;
    print_json(&RelationView::new(relation, inverse))?;
    Ok(())
}

async fn remove(client: &LinearClient, id: &str, kind: RelationKind, other: &str) -> Result<()> {
    let matches: Vec<RelationView> = fetch_views(client, id)
        .await?
        .into_iter()
        .filter(|v| {
            v.kind == Some(kind)
                && (v.issue.id == other || v.issue.identifier.eq_ignore_ascii_case(other))
        })
        .collect();

    if matches.is_empty() {
        bail!("no '{}' relation from {id} to {other} found", kind.name());
    }

    let mut success = true;
    for view in &matches {
        success &= client.delete_issue_relation(&view.id).await?;
    }

    print_json(&serde_json::json!({ "success": success, "deleted": matches }))?;
    Ok(())
}
