use crate::types::common::UserSummary;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub color: String,
    pub state: String,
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
