pub use crate::types::common::TeamSummary;
pub use crate::types::common::UserSummary;
use crate::types::patch::Patch;
use crate::types::workflow_state::WorkflowState;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelSummary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelNodes {
    pub nodes: Vec<LabelSummary>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(deserialize_with = "crate::whole_number::deserialize")]
    pub priority: i32,
    pub priority_label: String,
    pub state: WorkflowState,
    pub assignee: Option<UserSummary>,
    pub team: TeamSummary,
    pub project: Option<ProjectSummary>,
    pub labels: LabelNodes,
    pub url: String,
    pub due_date: Option<String>,
    #[serde(default, deserialize_with = "crate::whole_number::deserialize_option")]
    pub estimate: Option<i32>,
    pub branch_name: String,
    pub created_at: String,
    pub updated_at: String,
}

/// An issue's UUID, identifier and team.
///
/// Batch mutations accept only UUIDs, so identifiers such as `ENG-123` must be
/// resolved to this first.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IssueRef {
    pub id: String,
    pub identifier: String,
    pub team: TeamSummary,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCreateInput {
    pub team_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueUpdateInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub assignee_id: Patch<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed_label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_id: Option<String>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub estimate: Patch<i32>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub due_date: Patch<String>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub parent_id: Patch<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn update_input_sets_parent_id() {
        let input = IssueUpdateInput {
            parent_id: Patch::Set("ENG-100".to_owned()),
            ..IssueUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "parentId": "ENG-100" })
        );
    }

    #[test]
    fn update_input_clears_parent_id_with_null() {
        let input = IssueUpdateInput {
            parent_id: Patch::Clear,
            ..IssueUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "parentId": null })
        );
    }

    #[test]
    fn update_input_sets_assignee_estimate_and_due_date() {
        let input = IssueUpdateInput {
            assignee_id: Patch::Set("user-1".to_owned()),
            estimate: Patch::Set(3),
            due_date: Patch::Set("2026-06-01".to_owned()),
            ..IssueUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "assigneeId": "user-1", "estimate": 3, "dueDate": "2026-06-01" })
        );
    }

    #[test]
    fn update_input_clears_assignee_estimate_and_due_date_with_null() {
        let input = IssueUpdateInput {
            assignee_id: Patch::Clear,
            estimate: Patch::Clear,
            due_date: Patch::Clear,
            ..IssueUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "assigneeId": null, "estimate": null, "dueDate": null })
        );
    }

    #[test]
    fn update_input_omits_unchanged_parent_id() {
        let input = IssueUpdateInput {
            title: Some("New title".to_owned()),
            ..IssueUpdateInput::default()
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "title": "New title" })
        );
    }
}
