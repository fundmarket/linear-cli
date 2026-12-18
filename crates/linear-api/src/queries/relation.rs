pub use crate::queries::common::DeletePayload;
use crate::types::relation::IssueRelation;
use crate::types::relation::IssueRelationCreateInput;
use crate::types::relation::IssueRelationUpdateInput;
use crate::types::relation::IssueRelations;
use serde::Deserialize;
use serde::Serialize;

macro_rules! relation_fields {
    () => {
        "id type \
         issue { id identifier title state { id name type color } } \
         relatedIssue { id identifier title state { id name type color } }"
    };
}

pub const ISSUE_RELATIONS_QUERY: &str = concat!(
    "query IssueRelations($id: String!) { issue(id: $id) {",
    " relations(first: 250) { nodes { ",
    relation_fields!(),
    " } pageInfo { hasNextPage endCursor hasPreviousPage startCursor } }",
    " inverseRelations(first: 250) { nodes { ",
    relation_fields!(),
    " } pageInfo { hasNextPage endCursor hasPreviousPage startCursor } }",
    " } }"
);

pub const ISSUE_RELATION_CREATE_MUTATION: &str = concat!(
    "mutation IssueRelationCreate($input: IssueRelationCreateInput!) {",
    " issueRelationCreate(input: $input) { success issueRelation { ",
    relation_fields!(),
    " } } }"
);

pub const ISSUE_RELATION_UPDATE_MUTATION: &str = concat!(
    "mutation IssueRelationUpdate($id: String!, $input: IssueRelationUpdateInput!) {",
    " issueRelationUpdate(id: $id, input: $input) { success issueRelation { ",
    relation_fields!(),
    " } } }"
);

pub const ISSUE_RELATION_DELETE_MUTATION: &str = "mutation IssueRelationDelete($id: String!) { issueRelationDelete(id: $id) { entityId lastSyncId success } }";

// ── Response types ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct IssueRelationsResponse {
    pub issue: IssueRelations,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationCreateResponse {
    pub issue_relation_create: IssueRelationPayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationUpdateResponse {
    pub issue_relation_update: IssueRelationPayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationPayload {
    pub success: bool,
    pub issue_relation: IssueRelation,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRelationDeleteResponse {
    pub issue_relation_delete: DeletePayload,
}

// ── Variable types ──────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct IssueRelationCreateVariables {
    pub input: IssueRelationCreateInput,
}

#[derive(Debug, Serialize)]
pub struct IssueRelationUpdateVariables {
    pub id: String,
    pub input: IssueRelationUpdateInput,
}
