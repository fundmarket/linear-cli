use crate::pagination::Connection;
use crate::types::label::IssueLabel;
use serde::Deserialize;
use serde::Serialize;

pub const LABELS_QUERY: &str = r#"
    query IssueLabels($filter: IssueLabelFilter, $first: Int) {
        issueLabels(filter: $filter, first: $first) {
            nodes {
                id name color description isGroup createdAt
            }
            pageInfo { hasNextPage endCursor }
        }
    }
"#;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelsResponse {
    pub issue_labels: Connection<IssueLabel>,
}

#[derive(Debug, Serialize)]
pub struct LabelsVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
}
