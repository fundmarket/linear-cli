use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct IdVariable {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct DeletePayload {
    pub success: bool,
}
