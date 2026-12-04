use crate::pagination::Connection;
use crate::types::workflow_state::WorkflowStateDetails;
use serde::Deserialize;
use serde::Serialize;

pub const WORKFLOW_STATES_QUERY: &str = r#"
    query WorkflowStates($filter: WorkflowStateFilter, $first: Int) {
        workflowStates(filter: $filter, first: $first) {
            nodes {
                id name type color description position team { id name key }
            }
            pageInfo { hasNextPage endCursor }
        }
    }
"#;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStatesResponse {
    pub workflow_states: Connection<WorkflowStateDetails>,
}

#[derive(Debug, Serialize)]
pub struct WorkflowStatesVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
}
