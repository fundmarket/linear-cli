/// A secret that authenticates requests to the Linear API.
#[derive(Clone)]
pub enum Credential {
    /// A personal API key, sent as-is in `Authorization`.
    ApiKey(String),
    /// An OAuth access token, sent as `Authorization: Bearer <token>`.
    AccessToken(String),
}

impl Credential {
    /// The value of the `Authorization` header for this credential.
    pub fn authorization(&self) -> String {
        match self {
            Self::ApiKey(key) => key.clone(),
            Self::AccessToken(token) => format!("Bearer {token}"),
        }
    }
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ApiKey(_) => f.write_str("ApiKey(..)"),
            Self::AccessToken(_) => f.write_str("AccessToken(..)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_is_sent_without_prefix() {
        let credential = Credential::ApiKey("lin_api_abc".to_owned());
        assert_eq!(credential.authorization(), "lin_api_abc");
    }

    #[test]
    fn access_token_is_sent_as_bearer() {
        let credential = Credential::AccessToken("lin_oauth_abc".to_owned());
        assert_eq!(credential.authorization(), "Bearer lin_oauth_abc");
    }

    #[test]
    fn debug_hides_the_secret() {
        let credential = Credential::AccessToken("secret".to_owned());
        assert_eq!(format!("{credential:?}"), "AccessToken(..)");
    }
}
