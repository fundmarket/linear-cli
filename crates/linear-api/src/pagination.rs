use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
    pub has_previous_page: bool,
    pub start_cursor: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection<T> {
    pub nodes: Vec<T>,
    pub page_info: PageInfo,
}

/// Selects one page of a connection: up to `first` nodes after the `after`
/// cursor, or up to `last` nodes before the `before` cursor. Linear rejects
/// `first` or `last` above 250.
///
/// Serializes to the `$first`/`$after`/`$last`/`$before` variables of a list
/// query.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct PageArgs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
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
                ..PageArgs::default()
            })
            .unwrap(),
            serde_json::json!({ "first": 20, "after": "cursor" })
        );
        assert_eq!(
            serde_json::to_value(PageArgs {
                last: Some(20),
                before: Some("cursor".to_owned()),
                ..PageArgs::default()
            })
            .unwrap(),
            serde_json::json!({ "last": 20, "before": "cursor" })
        );
    }
}
