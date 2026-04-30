use crate::types::User;
use serde::Deserialize;

pub const VIEWER_QUERY: &str = r#"
    query Viewer {
        viewer {
            id
            name
            displayName
            email
            active
            admin
        }
    }
"#;

#[derive(Debug, Deserialize)]
pub struct ViewerResponse {
    pub viewer: User,
}
