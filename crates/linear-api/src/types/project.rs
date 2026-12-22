use crate::types::common::UserSummary;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    pub id: String,
    pub name: String,
    pub color: String,
    /// One of the schema's `ProjectStatusType` values, e.g. `started`.
    #[serde(rename = "type")]
    pub status_type: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub color: String,
    pub status: ProjectStatus,
    pub priority: i32,
    pub priority_label: String,
    pub progress: f64,
    pub lead: Option<UserSummary>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub url: String,
    pub created_at: String,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_serializes_as_returned() {
        let returned = concat!(
            r##"{"id":"p1","name":"Launch","description":"","icon":null,"color":"#bec2c8","##,
            r##""status":{"id":"s1","name":"In Progress","color":"#f2c94c","type":"started"},"##,
            r##""priority":2,"priorityLabel":"High","progress":0.5,"lead":null,"##,
            r##""startDate":null,"targetDate":"2026-06-01","url":"https://linear.app/x/project/launch","##,
            r##""createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z"}"##,
        );
        let project: Project = serde_json::from_str(returned).unwrap();
        assert_eq!(serde_json::to_string(&project).unwrap(), returned);
    }
}
