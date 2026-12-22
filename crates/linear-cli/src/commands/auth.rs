use crate::config::Config;
use crate::config::Secret;
use crate::config::load_credential;
use crate::output;
use anyhow::Context;
use anyhow::Result;
use clap::Subcommand;
use linear_api::Credential;
use linear_api::LinearClient;
use linear_api::oauth;

const LOGIN_HELP: &str = r##"Checks the key against Linear, then stores it in the config file. Without
--token, prompts for the key and reads it from stdin. A config file that can't
be parsed is replaced.

Examples:
  linear auth login
  linear auth login --token "$LINEAR_KEY"
"##;

const LOGOUT_HELP: &str = r##"Removes the API key from the config file. LINEAR_ACCESS_TOKEN and
LINEAR_API_KEY are not affected. A config file that can't be parsed is
replaced.

Examples:
  linear auth logout
"##;

const STATUS_HELP: &str = r##"Prints the config file path and the authenticated user to stderr. Exits
non-zero when no credential is set or the credential fails to authenticate.

Examples:
  linear auth status
"##;

const TOKEN_HELP: &str = r##"Requests a token with the client_credentials grant, which must be turned on
for the OAuth app in Linear. The token acts as the app, not as a person.
Prefer LINEAR_CLIENT_SECRET to --client-secret, which other processes on the
machine may be able to see.

The token is printed, not stored: set LINEAR_ACCESS_TOKEN to use it. It has no
refresh token, so request a new one before it expires. Reuse it across commands
instead of requesting one for each.

Requesting other scopes than before replaces the app's existing credentials in
the workspace, so use the same --scope everywhere the app is used. The request
also replaces an installation made with the authorization code grant.

Output:
  Linear's response: access_token, token_type, expires_in (seconds) and scope.
  scope is a space-separated string, or an array for OAuth apps created before
  December 2023.

Examples:
  linear auth token --client-id "$ID" --client-secret "$SECRET" --scope read

  # With LINEAR_CLIENT_ID and LINEAR_CLIENT_SECRET set
  LINEAR_ACCESS_TOKEN=$(linear auth token --scope read,write | jq -r .access_token)
  export LINEAR_ACCESS_TOKEN
"##;

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Authenticate with a Linear API key
    #[command(after_long_help = LOGIN_HELP)]
    Login {
        /// API key (reads from stdin if not provided)
        #[arg(long)]
        token: Option<Secret>,
    },
    /// Remove stored credentials
    #[command(after_long_help = LOGOUT_HELP)]
    Logout,
    /// Show current authentication status
    #[command(after_long_help = STATUS_HELP)]
    Status,
    /// Fetch an access token with an OAuth app's client ID and secret
    #[command(after_long_help = TOKEN_HELP)]
    Token {
        /// Client ID of the OAuth app
        #[arg(long, env = "LINEAR_CLIENT_ID", value_parser = non_blank)]
        client_id: String,
        /// Client secret of the OAuth app
        #[arg(long, env = "LINEAR_CLIENT_SECRET", hide_env_values = true, value_parser = non_blank_secret)]
        client_secret: Secret,
        /// Scopes to request, comma-separated (e.g. read,write)
        #[arg(long, required = true, value_delimiter = ',', value_parser = non_blank)]
        scope: Vec<String>,
    },
}

impl AuthCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            // These manage credentials, not the content of the Linear workspace.
            Self::Login { .. } | Self::Logout | Self::Status | Self::Token { .. } => false,
        }
    }
}

pub async fn run(command: &AuthCommand) -> Result<()> {
    match command {
        AuthCommand::Login { token } => login(token.as_ref().map(Secret::expose)).await,
        AuthCommand::Logout => logout(),
        AuthCommand::Status => status().await,
        AuthCommand::Token {
            client_id,
            client_secret,
            scope,
        } => {
            let token =
                oauth::client_credentials_token(client_id, client_secret.expose(), scope).await?;
            output::print_json(&token)
        }
    }
}

/// Trims surrounding whitespace and rejects a value with nothing else in it.
fn non_blank(value: &str) -> Result<String, &'static str> {
    match value.trim() {
        "" => Err("cannot be blank"),
        value => Ok(value.to_owned()),
    }
}

fn non_blank_secret(value: &str) -> Result<Secret, &'static str> {
    non_blank(value).map(Secret::from)
}

async fn login(token: Option<&str>) -> Result<()> {
    let input = match token {
        Some(key) => key.to_owned(),
        None => {
            eprintln!("Enter your Linear API key:");
            let mut input = String::new();
            std::io::stdin()
                .read_line(&mut input)
                .context("failed to read from stdin")?;
            input
        }
    };
    let api_key = input.trim().to_owned();

    if api_key.is_empty() {
        anyhow::bail!("API key cannot be empty");
    }

    // Verify the key works
    let client = LinearClient::new(&Credential::ApiKey(api_key.clone()))?;
    let user = client.viewer().await.map_err(|e| {
        let context = verification_failure(&e);
        anyhow::Error::new(e).context(context)
    })?;

    let mut config = Config::load_for_update()?;
    config.api_key = Some(Secret::from(api_key));
    config.save()?;

    eprintln!("Authenticated as {} ({})", user.display_name, user.email);
    Ok(())
}

/// What a failure to fetch the user says about the API key: it is only invalid
/// if Linear rejected it, not if e.g. the connection failed.
fn verification_failure(error: &linear_api::Error) -> &'static str {
    match error {
        linear_api::Error::GraphQl(errors) if errors.iter().any(|e| e.is_authentication_error) => {
            "invalid API key"
        }
        _ => "failed to verify the API key",
    }
}

fn logout() -> Result<()> {
    let mut config = Config::load_for_update()?;
    config.api_key = None;
    config.save()?;
    eprintln!("Logged out.");
    Ok(())
}

async fn status() -> Result<()> {
    eprintln!("Config file: {}", Config::path()?.display());
    let credential = load_credential()?;
    let user = match LinearClient::new(&credential) {
        Ok(client) => client.viewer().await,
        Err(e) => Err(e),
    }
    .context("credentials are set but failed to authenticate")?;
    eprintln!("Authenticated as {} ({})", user.display_name, user.email);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::verification_failure;
    use crate::cli::Cli;
    use clap::Parser;
    use linear_api::Error;

    fn graphql_error(extensions: &str) -> Error {
        let error = format!(r#"[{{"message": "Boom", "extensions": {extensions}}}]"#);
        Error::GraphQl(serde_json::from_str(&error).unwrap())
    }

    #[test]
    fn key_rejected_by_linear_is_invalid() {
        let error = graphql_error(r#"{"code": "AUTHENTICATION_ERROR"}"#);
        assert_eq!(verification_failure(&error), "invalid API key");
    }

    #[test]
    fn other_failures_do_not_blame_the_key() {
        for error in [
            graphql_error(r#"{"code": "RATELIMITED"}"#),
            Error::NoData,
            Error::UnexpectedResponse {
                status: 401,
                body: "<html>".to_owned(),
            },
        ] {
            assert_eq!(
                verification_failure(&error),
                "failed to verify the API key",
                "{error}"
            );
        }
    }

    #[test]
    fn debug_hides_secrets() {
        let commands: [&[&str]; 2] = [
            &["linear", "auth", "login", "--token", "SECRET"],
            &[
                "linear",
                "auth",
                "token",
                "--client-id",
                "id",
                "--client-secret",
                "SECRET",
                "--scope",
                "read",
            ],
        ];
        for args in commands {
            let debug = format!("{:?}", Cli::try_parse_from(args).unwrap());
            assert!(debug.contains("Secret(..)"), "{debug}");
            assert!(!debug.contains("SECRET"), "{debug}");
        }
    }
}
