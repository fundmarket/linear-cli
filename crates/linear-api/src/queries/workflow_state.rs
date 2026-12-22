use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::workflow_state::WorkflowStateDetails;
use serde::Deserialize;
use serde::Serialize;

pub const WORKFLOW_STATES_QUERY: &str = concat!(
    "query WorkflowStates($filter: WorkflowStateFilter, $first: Int, $after: String, $last: Int, $before: String) {",
    " workflowStates(filter: $filter, first: $first, after: $after, last: $last, before: $before) { nodes { ",
    workflow_state_details_fields!(),
    " } ",
    page_info!(),
    " } }",
);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStatesResponse {
    pub workflow_states: Connection<WorkflowStateDetails>,
}

#[derive(Debug, Serialize)]
pub struct WorkflowStatesVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(flatten)]
    pub page: PageArgs,
}
