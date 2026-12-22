use crate::types::User;
use serde::Deserialize;

pub const VIEWER_QUERY: &str = concat!("query Viewer { viewer { ", user_fields!(), " } }");

#[derive(Debug, Deserialize)]
pub struct ViewerResponse {
    pub viewer: User,
}
