use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlError {
    pub message: String,
    /// Response fields the error applies to, outermost first.
    #[serde(default)]
    pub path: Vec<serde_json::Value>,
}

impl std::fmt::Display for GraphQlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("GraphQL error: {}", join_messages(.0))]
    GraphQl(Vec<GraphQlError>),

    #[error("JSON deserialization error: {0}")]
    Deserialize(#[from] serde_json::Error),

    #[error("credential contains characters that are not allowed in an HTTP header")]
    InvalidCredential,

    /// A mutation's payload reported `success: false`.
    #[error("{0} reported success: false")]
    MutationFailed(&'static str),

    /// A successful mutation's payload lacks the entity it should contain.
    #[error("{mutation} returned no {entity}")]
    MissingEntity {
        mutation: &'static str,
        entity: &'static str,
    },

    #[error("API returned no data")]
    NoData,

    /// The response body is not a GraphQL response, e.g. an error page from a
    /// proxy.
    #[error("unexpected response (HTTP {status}): {body}")]
    UnexpectedResponse {
        status: u16,
        /// The start of the body, decoded as lossy UTF-8.
        body: String,
    },
}

fn join_messages(errors: &[GraphQlError]) -> String {
    if errors.is_empty() {
        return "unknown error".to_owned();
    }
    errors
        .iter()
        .map(|e| e.message.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}
