use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::User;
use serde::Deserialize;
use serde::Serialize;

pub const USERS_QUERY: &str = r#"
    query Users($filter: UserFilter, $includeDisabled: Boolean, $first: Int, $after: String, $last: Int, $before: String) {
        users(filter: $filter, includeDisabled: $includeDisabled, first: $first, after: $after, last: $last, before: $before) {
            nodes {
                id name displayName email active admin
            }
            pageInfo { hasNextPage endCursor hasPreviousPage startCursor }
        }
    }
"#;

#[derive(Debug, Deserialize)]
pub struct UsersResponse {
    pub users: Connection<User>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsersVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    pub include_disabled: bool,
    #[serde(flatten)]
    pub page: PageArgs,
}
