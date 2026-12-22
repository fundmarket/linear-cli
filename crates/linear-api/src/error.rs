use serde::Deserialize;
use serde::Deserializer;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlError {
    /// The raw message, e.g. `Entity not found: Team`.
    pub message: String,
    /// Response fields the error applies to, outermost first.
    #[serde(default)]
    pub path: Vec<serde_json::Value>,
    /// Linear's explanation of the error for end users, from
    /// `extensions.userPresentableMessage`.
    #[serde(
        rename = "extensions",
        default,
        deserialize_with = "user_presentable_message"
    )]
    pub user_presentable_message: Option<String>,
}

impl std::fmt::Display for GraphQlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            self.user_presentable_message
                .as_ref()
                .unwrap_or(&self.message),
        )
    }
}

fn user_presentable_message<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Extensions {
        user_presentable_message: Option<String>,
    }
    let extensions = Option::<Extensions>::deserialize(deserializer)?;
    Ok(extensions.and_then(|e| e.user_presentable_message))
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP error")]
    Http(#[from] reqwest::Error),

    #[error("GraphQL error: {}", join_messages(.0))]
    GraphQl(Vec<GraphQlError>),

    #[error("JSON deserialization error")]
    Deserialize(#[from] serde_json::Error),

    #[error("credential contains characters that are not allowed in an HTTP header")]
    InvalidCredential,

    /// The OAuth token endpoint rejected the request.
    #[error("OAuth error: {0}")]
    OAuth(String),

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
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> GraphQlError {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn user_presentable_message_is_preferred() {
        let error = parse(
            r#"{
                "message": "Entity not found: Team",
                "path": ["team"],
                "extensions": {
                    "type": "invalid input",
                    "userPresentableMessage": "Could not find referenced Team."
                }
            }"#,
        );
        assert_eq!(error.message, "Entity not found: Team");
        assert_eq!(
            error.user_presentable_message.as_deref(),
            Some("Could not find referenced Team.")
        );
        assert_eq!(error.to_string(), "Could not find referenced Team.");
    }

    #[test]
    fn message_is_shown_without_a_user_presentable_message() {
        let error = parse(r#"{"message": "Boom", "extensions": {"code": "INTERNAL"}}"#);
        assert_eq!(error.user_presentable_message, None);
        assert_eq!(error.to_string(), "Boom");
    }

    #[test]
    fn extensions_may_be_missing_or_null() {
        assert_eq!(parse(r#"{"message": "Boom"}"#).to_string(), "Boom");
        assert_eq!(
            parse(r#"{"message": "Boom", "extensions": null}"#).to_string(),
            "Boom"
        );
    }

    #[test]
    fn every_error_is_shown() {
        let errors = vec![
            parse(r#"{"message": "a", "extensions": {"userPresentableMessage": "A"}}"#),
            parse(r#"{"message": "b"}"#),
        ];
        assert_eq!(Error::GraphQl(errors).to_string(), "GraphQL error: A; b");
    }

    #[test]
    fn no_errors_is_an_unknown_error() {
        assert_eq!(
            Error::GraphQl(Vec::new()).to_string(),
            "GraphQL error: unknown error"
        );
    }

    #[test]
    fn source_is_left_to_the_error_chain() {
        let source = serde_json::from_str::<String>("1").unwrap_err();
        let source_message = source.to_string();
        let error = Error::from(source);
        assert_eq!(error.to_string(), "JSON deserialization error");
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            source_message
        );

        let source = reqwest::Client::new().get("not a url").build().unwrap_err();
        let source_message = source.to_string();
        let error = Error::from(source);
        assert_eq!(error.to_string(), "HTTP error");
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            source_message
        );
    }
}
