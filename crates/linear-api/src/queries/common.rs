use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct IdVariable {
    pub id: String,
}

/// The payload of a delete mutation, selected as `entityId lastSyncId success`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletePayload {
    pub entity_id: String,
    /// A `Float` in the schema; kept as a JSON number so that a whole number
    /// prints without a fraction.
    pub last_sync_id: serde_json::Number,
    pub success: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn delete_payload_serializes_as_returned() {
        let returned = json!({ "entityId": "uuid-1", "lastSyncId": 123_456_789, "success": true });
        let payload: DeletePayload = serde_json::from_value(returned.clone()).unwrap();
        assert_eq!(serde_json::to_value(&payload).unwrap(), returned);
    }
}
