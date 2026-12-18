use crate::pagination::Connection;
use crate::types::workflow_state::WorkflowState;
use serde::Deserialize;
use serde::Serialize;

/// The type of a relation, as stored by Linear.
///
/// Relations are directional: `blocks` means `issue` blocks `related_issue`,
/// and `duplicate` means `issue` is a duplicate of `related_issue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueRelationType {
    Blocks,
    Duplicate,
    Related,
    Similar,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedIssueSummary {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub state: WorkflowState,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelation {
    pub id: String,
    #[serde(rename = "type")]
    pub relation_type: String,
    pub issue: RelatedIssueSummary,
    pub related_issue: RelatedIssueSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationCreateInput {
    /// Issue ID or identifier (e.g. ENG-123).
    pub issue_id: String,
    /// Related issue ID or identifier (e.g. ENG-456).
    pub related_issue_id: String,
    #[serde(rename = "type")]
    pub relation_type: IssueRelationType,
}

/// Changes to a relation; fields left as `None` are unchanged.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationUpdateInput {
    /// Issue ID or identifier (e.g. ENG-123).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue_id: Option<String>,
    /// Related issue ID or identifier (e.g. ENG-456).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_issue_id: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub relation_type: Option<IssueRelationType>,
}

/// The relations of an issue in both directions, the first 250 of each.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelations {
    /// Relations where the issue is the source (`issue`).
    pub relations: Connection<IssueRelation>,
    /// Relations where the issue is the target (`related_issue`).
    pub inverse_relations: Connection<IssueRelation>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn relation_json(id: &str, relation_type: &str) -> serde_json::Value {
        let summary = |id: &str, identifier: &str| {
            json!({
                "id": id,
                "identifier": identifier,
                "title": format!("Title of {identifier}"),
                "state": { "id": "state-1", "name": "Todo", "type": "unstarted", "color": "#000000" },
            })
        };
        json!({
            "id": id,
            "type": relation_type,
            "issue": summary("uuid-1", "ENG-1"),
            "relatedIssue": summary("uuid-2", "ENG-2"),
        })
    }

    #[test]
    fn issue_relations_serialize_as_returned() {
        let page_info = |has_next_page: bool| {
            json!({
                "hasNextPage": has_next_page,
                "endCursor": "end",
                "hasPreviousPage": false,
                "startCursor": "start",
            })
        };
        let returned = json!({
            "relations": {
                "nodes": [relation_json("rel-1", "blocks")],
                "pageInfo": page_info(true),
            },
            "inverseRelations": {
                "nodes": [relation_json("rel-2", "supersedes")],
                "pageInfo": page_info(false),
            },
        });
        let relations: IssueRelations = serde_json::from_value(returned.clone()).unwrap();
        assert_eq!(serde_json::to_value(&relations).unwrap(), returned);
    }

    #[test]
    fn update_input_sends_only_changed_fields() {
        assert_eq!(
            serde_json::to_value(IssueRelationUpdateInput::default()).unwrap(),
            json!({})
        );
        let input = IssueRelationUpdateInput {
            relation_type: Some(IssueRelationType::Duplicate),
            ..IssueRelationUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "type": "duplicate" })
        );
        let input = IssueRelationUpdateInput {
            issue_id: Some("ENG-1".to_owned()),
            related_issue_id: Some("ENG-2".to_owned()),
            relation_type: Some(IssueRelationType::Blocks),
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "issueId": "ENG-1", "relatedIssueId": "ENG-2", "type": "blocks" })
        );
    }

    #[test]
    fn relation_types_serialize_as_api_names() {
        let cases = [
            (IssueRelationType::Blocks, "blocks"),
            (IssueRelationType::Duplicate, "duplicate"),
            (IssueRelationType::Related, "related"),
            (IssueRelationType::Similar, "similar"),
        ];
        for (relation_type, name) in cases {
            assert_eq!(serde_json::to_value(relation_type).unwrap(), json!(name));
        }
    }
}
