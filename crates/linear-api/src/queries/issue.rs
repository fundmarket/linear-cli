use crate::pagination::Connection;
use crate::types::issue::Issue;
use crate::types::workflow_state::WorkflowState;
use serde::Deserialize;
use serde::Serialize;

macro_rules! issue_query {
    ($head:literal, $tail:literal) => {
        concat!(
            $head,
            " id identifier title description priority priorityLabel",
            " state { id name type color }",
            " assignee { id name displayName }",
            " team { id name key }",
            " project { id name }",
            " labels { nodes { id name } }",
            " url dueDate estimate branchName createdAt updatedAt ",
            $tail,
        )
    };
}

pub const ISSUE_QUERY: &str = issue_query!("query Issue($id: String!) { issue(id: $id) {", "} }");

pub const ISSUES_QUERY: &str = issue_query!(
    "query Issues($filter: IssueFilter, $first: Int, $after: String) { issues(filter: $filter, first: $first, after: $after) { nodes {",
    "} pageInfo { hasNextPage endCursor } } }"
);

pub const SEARCH_ISSUES_QUERY: &str = issue_query!(
    "query SearchIssues($term: String!, $first: Int, $after: String) { searchIssues(term: $term, first: $first, after: $after) { nodes {",
    "} pageInfo { hasNextPage endCursor } } }"
);

pub const ISSUE_CREATE_MUTATION: &str = issue_query!(
    "mutation IssueCreate($input: IssueCreateInput!) { issueCreate(input: $input) { success issue {",
    "} } }"
);

pub const ISSUE_UPDATE_MUTATION: &str = issue_query!(
    "mutation IssueUpdate($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success issue {",
    "} } }"
);

pub const ISSUE_BATCH_UPDATE_MUTATION: &str = issue_query!(
    "mutation IssueBatchUpdate($ids: [UUID!]!, $input: IssueUpdateInput!) { issueBatchUpdate(ids: $ids, input: $input) { success issues {",
    "} } }"
);

/// Maximum number of issues `issueBatchUpdate` accepts per call.
pub const ISSUE_BATCH_UPDATE_LIMIT: usize = 50;

/// Response field alias for the `index`th issue in [`resolve_issues_query`].
pub fn resolve_issues_alias(index: usize) -> String {
    format!("i{index}")
}

/// A query that looks up `count` issues by ID or identifier, one aliased
/// `issue` field per variable `$i0`, `$i1`, ….
pub fn resolve_issues_query(count: usize) -> String {
    let params = (0..count)
        .map(|i| format!("${}: String!", resolve_issues_alias(i)))
        .collect::<Vec<_>>()
        .join(", ");
    let fields = (0..count)
        .map(|i| {
            let alias = resolve_issues_alias(i);
            format!("{alias}: issue(id: ${alias}) {{ id identifier team {{ id name key }} }}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("query ResolveIssues({params}) {{ {fields} }}")
}

pub const ISSUE_WITH_TEAM_STATES_QUERY: &str = r#"
    query IssueWithTeamStates($id: String!) {
        issue(id: $id) {
            id
            identifier
            team {
                states {
                    nodes {
                        id
                        name
                        type
                        color
                    }
                }
            }
        }
    }
"#;

// ── Response types ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct IssueResponse {
    pub issue: Issue,
}

#[derive(Debug, Deserialize)]
pub struct IssuesResponse {
    pub issues: Connection<Issue>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIssuesResponse {
    pub search_issues: Connection<Issue>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCreatePayloadResponse {
    pub issue_create: IssuePayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueUpdatePayloadResponse {
    pub issue_update: IssuePayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueBatchUpdatePayloadResponse {
    pub issue_batch_update: IssueBatchPayload,
}

#[derive(Debug, Deserialize)]
pub struct IssueBatchPayload {
    pub success: bool,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Deserialize)]
pub struct IssuePayload {
    pub success: bool,
    pub issue: Issue,
}

#[derive(Debug, Deserialize)]
pub struct IssueWithTeamStatesResponse {
    pub issue: IssueWithTeamStates,
}

#[derive(Debug, Deserialize)]
pub struct IssueWithTeamStates {
    pub id: String,
    pub identifier: String,
    pub team: TeamWithStates,
}

#[derive(Debug, Deserialize)]
pub struct TeamWithStates {
    pub states: StatesConnection,
}

#[derive(Debug, Deserialize)]
pub struct StatesConnection {
    pub nodes: Vec<WorkflowState>,
}

// ── Variable types ──────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct IdVariable {
    pub id: String,
}

#[derive(Debug, Serialize)]
pub struct IssuesVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchIssuesVariables {
    pub term: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IssueCreateVariables {
    pub input: crate::types::issue::IssueCreateInput,
}

#[derive(Debug, Serialize)]
pub struct IssueUpdateVariables {
    pub id: String,
    pub input: crate::types::issue::IssueUpdateInput,
}

#[derive(Debug, Serialize)]
pub struct IssueBatchUpdateVariables<'a> {
    pub ids: &'a [String],
    pub input: &'a crate::types::issue::IssueUpdateInput,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_issues_query_aliases_each_issue() {
        assert_eq!(
            resolve_issues_query(2),
            "query ResolveIssues($i0: String!, $i1: String!) { \
             i0: issue(id: $i0) { id identifier team { id name key } } \
             i1: issue(id: $i1) { id identifier team { id name key } } }"
        );
    }
}
