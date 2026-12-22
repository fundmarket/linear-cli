use crate::client::http_client;
use crate::client::unexpected_response;
use crate::error::Error;
use reqwest::StatusCode;
use reqwest::header::HeaderMap;
use serde::Deserialize;
use serde::Serialize;

const TOKEN_URL: &str = "https://api.linear.app/oauth/token";

/// The token endpoint's response to a successful request.
#[derive(Clone, Deserialize, Serialize)]
pub struct OAuthToken {
    pub access_token: String,
    pub token_type: String,
    /// Seconds until the token expires.
    pub expires_in: u64,
    /// The granted scopes: a space-separated string, or an array of strings
    /// for OAuth apps created before December 2023.
    pub scope: serde_json::Value,
}

impl std::fmt::Debug for OAuthToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthToken")
            .field("token_type", &self.token_type)
            .field("expires_in", &self.expires_in)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize)]
struct ClientCredentialsRequest<'a> {
    grant_type: &'static str,
    client_id: &'a str,
    client_secret: &'a str,
    /// Comma-separated.
    scope: String,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
    error_description: Option<String>,
}

/// Requests an app-actor access token with the `client_credentials` grant.
pub async fn client_credentials_token(
    client_id: &str,
    client_secret: &str,
    scopes: &[String],
) -> Result<OAuthToken, Error> {
    let request = ClientCredentialsRequest {
        grant_type: "client_credentials",
        client_id,
        client_secret,
        scope: scopes.join(","),
    };
    let response = http_client(HeaderMap::new(), TOKEN_URL)?
        .post(TOKEN_URL)
        .form(&request)
        .send()
        .await?;
    let status = response.status();
    let body = response.bytes().await?;
    parse_token_response(status, &body)
}

fn parse_token_response(status: StatusCode, body: &[u8]) -> Result<OAuthToken, Error> {
    if let Ok(ErrorResponse {
        error,
        error_description,
    }) = serde_json::from_slice(body)
    {
        return Err(Error::OAuth(error_description.unwrap_or(error)));
    }
    if status.is_success() {
        // The body may hold a token, so the error must not quote it.
        return serde_json::from_slice(body).map_err(Error::Deserialize);
    }
    Err(unexpected_response(status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(status: u16, body: &str) -> Result<OAuthToken, Error> {
        parse_token_response(StatusCode::from_u16(status).unwrap(), body.as_bytes())
    }

    #[test]
    fn token_is_serialized_as_returned() {
        for scope in [r#""read write""#, r#"["read","write"]"#] {
            let body = format!(
                r#"{{"access_token":"secret","token_type":"Bearer","expires_in":2591999,"scope":{scope}}}"#
            );
            let token = parse(200, &body).unwrap();
            assert_eq!(serde_json::to_string(&token).unwrap(), body);
            assert!(!format!("{token:?}").contains("secret"));
        }
    }

    #[test]
    fn error_description_is_shown_whatever_the_status() {
        let body = r#"{"error":"Error","error_description":"Client does not support the client_credentials grant type"}"#;
        for status in [200, 400] {
            assert_eq!(
                parse(status, body).unwrap_err().to_string(),
                "OAuth error: Client does not support the client_credentials grant type"
            );
        }
    }

    #[test]
    fn error_code_is_shown_without_a_description() {
        let error = parse(401, r#"{"error":"invalid_client"}"#).unwrap_err();
        assert_eq!(error.to_string(), "OAuth error: invalid_client");
    }

    #[test]
    fn non_json_failure_reports_status_and_body() {
        let error = parse(502, "Bad Gateway").unwrap_err();
        assert_eq!(
            error.to_string(),
            "unexpected response (HTTP 502): Bad Gateway"
        );
    }

    #[test]
    fn mismatched_success_does_not_quote_the_token() {
        let error = parse(200, r#"{"access_token":"secret"}"#).unwrap_err();
        assert!(matches!(error, Error::Deserialize(_)));
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn request_is_form_encoded() {
        let request = ClientCredentialsRequest {
            grant_type: "client_credentials",
            client_id: "id",
            client_secret: "a&b",
            scope: "read,write".to_owned(),
        };
        let request = reqwest::Client::new()
            .post(TOKEN_URL)
            .form(&request)
            .build()
            .unwrap();
        assert_eq!(
            request.body().unwrap().as_bytes().unwrap(),
            b"grant_type=client_credentials&client_id=id&client_secret=a%26b&scope=read%2Cwrite"
        );
    }
}
