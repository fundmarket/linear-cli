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
