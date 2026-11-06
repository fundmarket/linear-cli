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

/// All relations of an issue, in both directions.
#[derive(Debug)]
pub struct IssueRelations {
    /// Relations where the issue is the source (`issue`).
    pub relations: Vec<IssueRelation>,
    /// Relations where the issue is the target (`related_issue`).
    pub inverse_relations: Vec<IssueRelation>,
}
