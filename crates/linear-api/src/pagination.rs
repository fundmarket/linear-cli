use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection<T> {
    pub nodes: Vec<T>,
    pub page_info: PageInfo,
}

/// Selects one page of a connection: up to `first` nodes after the `after`
/// cursor. Linear rejects `first` above 250.
///
/// Serializes to the `$first`/`$after` variables of a list query.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct PageArgs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_args_omit_unset_variables() {
        assert_eq!(
            serde_json::to_value(PageArgs::default()).unwrap(),
            serde_json::json!({})
        );
        assert_eq!(
            serde_json::to_value(PageArgs {
                first: Some(20),
                after: Some("cursor".to_owned()),
            })
            .unwrap(),
            serde_json::json!({ "first": 20, "after": "cursor" })
        );
    }
}
