use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::label::IssueLabel;
use serde::Deserialize;
use serde::Serialize;

pub const LABELS_QUERY: &str = concat!(
    "query IssueLabels($filter: IssueLabelFilter, $first: Int, $after: String, $last: Int, $before: String) {",
    " issueLabels(filter: $filter, first: $first, after: $after, last: $last, before: $before) { nodes { ",
    label_fields!(),
    " } ",
    page_info!(),
    " } }",
);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelsResponse {
    pub issue_labels: Connection<IssueLabel>,
}

#[derive(Debug, Serialize)]
pub struct LabelsVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(flatten)]
    pub page: PageArgs,
}
