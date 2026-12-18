use crate::types::common::UserSummary;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    pub body: String,
    pub user: Option<UserSummary>,
    pub created_at: String,
    pub updated_at: String,
    pub edited_at: Option<String>,
    pub url: String,
}
