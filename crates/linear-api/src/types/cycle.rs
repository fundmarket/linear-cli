use crate::types::common::TeamSummary;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub id: String,
    pub name: Option<String>,
    #[serde(deserialize_with = "crate::whole_number::deserialize")]
    pub number: i32,
    pub starts_at: String,
    pub ends_at: String,
    pub is_active: bool,
    pub is_next: bool,
    pub is_past: bool,
    pub progress: f64,
    pub team: TeamSummary,
    pub completed_at: Option<String>,
}
