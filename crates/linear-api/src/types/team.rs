use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub key: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub private: bool,
    pub cycles_enabled: bool,
    pub issue_estimation_type: String,
    pub created_at: String,
    pub updated_at: String,
}
