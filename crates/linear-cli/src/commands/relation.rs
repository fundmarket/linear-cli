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
    let matches = select_relations(fetch_views(client, id).await?, kind, other);

    if matches.is_empty() {
        bail!("no '{}' relation from {id} to {other} found", kind.name());
    }

    for view in &matches {
        client.delete_issue_relation(&view.id).await?;
    }

    print_json(&serde_json::json!({ "success": true, "deleted": matches }))?;
    Ok(())
}

/// The relations of `kind` to `other`, given as a UUID or an identifier in
/// any case.
fn select_relations(
    views: Vec<RelationView>,
    kind: RelationKind,
    other: &str,
) -> Vec<RelationView> {
    views
        .into_iter()
        .filter(|v| {
            v.kind == Some(kind)
                && (v.issue.id == other || v.issue.identifier.eq_ignore_ascii_case(other))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KINDS: [RelationKind; 6] = [
        RelationKind::Blocks,
        RelationKind::BlockedBy,
        RelationKind::Related,
        RelationKind::DuplicateOf,
        RelationKind::DuplicatedBy,
        RelationKind::Similar,
    ];

    fn summary(id: &str, identifier: &str) -> RelatedIssueSummary {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "identifier": identifier,
            "title": format!("Title of {identifier}"),
            "state": { "id": "state-1", "name": "Todo", "type": "unstarted", "color": "#000000" },
        }))
        .unwrap()
    }

    fn relation(id: &str, relation_type: &str) -> IssueRelation {
        IssueRelation {
            id: id.to_owned(),
            relation_type: relation_type.to_owned(),
            issue: summary("uuid-source", "ENG-1"),
            related_issue: summary("uuid-target", "ENG-2"),
        }
    }

    /// A view from ENG-1 with the given kind towards `other`.
    fn view(id: &str, kind: RelationKind, other_id: &str, other_identifier: &str) -> RelationView {
        RelationView {
            id: id.to_owned(),
            relation_type: kind.name().to_owned(),
            issue: summary(other_id, other_identifier),
            kind: Some(kind),
        }
    }

    fn ids(views: &[RelationView]) -> Vec<&str> {
        views.iter().map(|v| v.id.as_str()).collect()
    }

    #[test]
    fn to_api_maps_every_kind() {
        let cases = [
            (RelationKind::Blocks, (IssueRelationType::Blocks, false)),
            (RelationKind::BlockedBy, (IssueRelationType::Blocks, true)),
            (RelationKind::Related, (IssueRelationType::Related, false)),
            (
                RelationKind::DuplicateOf,
                (IssueRelationType::Duplicate, false),
            ),
            (
                RelationKind::DuplicatedBy,
                (IssueRelationType::Duplicate, true),
            ),
            (RelationKind::Similar, (IssueRelationType::Similar, false)),
        ];
        for (kind, expected) in cases {
            assert_eq!(kind.to_api(), expected, "{kind:?}");
        }
    }

    #[test]
    fn from_api_maps_every_type_and_direction() {
        let cases = [
            ("blocks", false, RelationKind::Blocks),
            ("blocks", true, RelationKind::BlockedBy),
            ("related", false, RelationKind::Related),
            ("related", true, RelationKind::Related),
            ("duplicate", false, RelationKind::DuplicateOf),
            ("duplicate", true, RelationKind::DuplicatedBy),
            ("similar", false, RelationKind::Similar),
            ("similar", true, RelationKind::Similar),
        ];
        for (relation_type, inverse, expected) in cases {
            assert_eq!(
                RelationKind::from_api(relation_type, inverse),
                Some(expected),
                "{relation_type} inverse={inverse}"
            );
        }
    }

    #[test]
    fn from_api_inverts_to_api() {
        for kind in ALL_KINDS {
            let (relation_type, inverse) = kind.to_api();
            let name = serde_json::to_value(relation_type).unwrap();
            assert_eq!(
                RelationKind::from_api(name.as_str().unwrap(), inverse),
                Some(kind),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn from_api_rejects_unknown_types() {
        for inverse in [false, true] {
            assert_eq!(RelationKind::from_api("supersedes", inverse), None);
            assert_eq!(RelationKind::from_api("", inverse), None);
            assert_eq!(RelationKind::from_api("Blocks", inverse), None);
        }
    }

    #[test]
    fn outgoing_view_shows_the_related_issue() {
        let view = RelationView::new(relation("rel-1", "blocks"), false);
        assert_eq!(view.id, "rel-1");
        assert_eq!(view.relation_type, "blocks");
        assert_eq!(view.kind, Some(RelationKind::Blocks));
        assert_eq!(view.issue.id, "uuid-target");
        assert_eq!(view.issue.identifier, "ENG-2");
    }

    #[test]
    fn incoming_view_shows_the_source_issue() {
        let view = RelationView::new(relation("rel-1", "blocks"), true);
        assert_eq!(view.id, "rel-1");
        assert_eq!(view.relation_type, "blocked-by");
        assert_eq!(view.kind, Some(RelationKind::BlockedBy));
        assert_eq!(view.issue.id, "uuid-source");
        assert_eq!(view.issue.identifier, "ENG-1");
    }

    #[test]
    fn view_of_unknown_type_keeps_the_api_type() {
        let view = RelationView::new(relation("rel-1", "supersedes"), false);
        assert_eq!(view.relation_type, "supersedes");
        assert_eq!(view.kind, None);
        assert_eq!(view.issue.identifier, "ENG-2");
    }

    #[test]
    fn select_matches_other_issue_by_uuid() {
        let views = vec![view("rel-1", RelationKind::Blocks, "uuid-2", "ENG-2")];
        let selected = select_relations(views, RelationKind::Blocks, "uuid-2");
        assert_eq!(ids(&selected), ["rel-1"]);
    }

    #[test]
    fn select_matches_other_issue_by_identifier_in_any_case() {
        for other in ["ENG-2", "eng-2", "Eng-2"] {
            let views = vec![view("rel-1", RelationKind::Blocks, "uuid-2", "ENG-2")];
            let selected = select_relations(views, RelationKind::Blocks, other);
            assert_eq!(ids(&selected), ["rel-1"], "{other}");
        }
    }

    #[test]
    fn select_ignores_other_kinds_and_other_issues() {
        let views = vec![
            view("rel-1", RelationKind::Blocks, "uuid-2", "ENG-2"),
            view("rel-2", RelationKind::BlockedBy, "uuid-2", "ENG-2"),
            view("rel-3", RelationKind::Related, "uuid-2", "ENG-2"),
            view("rel-4", RelationKind::Blocks, "uuid-3", "ENG-3"),
            view("rel-5", RelationKind::Blocks, "uuid-20", "ENG-20"),
            RelationView {
                kind: None,
                ..view("rel-6", RelationKind::Blocks, "uuid-2", "ENG-2")
            },
        ];
        let selected = select_relations(views, RelationKind::Blocks, "ENG-2");
        assert_eq!(ids(&selected), ["rel-1"]);
    }

    #[test]
    fn select_returns_every_match() {
        let views = vec![
            view("rel-1", RelationKind::Related, "uuid-2", "ENG-2"),
            view("rel-2", RelationKind::Related, "uuid-2", "ENG-2"),
        ];
        let selected = select_relations(views, RelationKind::Related, "ENG-2");
        assert_eq!(ids(&selected), ["rel-1", "rel-2"]);
    }

    #[test]
    fn select_with_no_match_is_empty() {
        let views = vec![view("rel-1", RelationKind::Blocks, "uuid-2", "ENG-2")];
        assert!(select_relations(views, RelationKind::Blocks, "ENG-9").is_empty());
    }
}
