use crate::config::Config;
use anyhow::Context;
use anyhow::Result;
use clap::Subcommand;
use linear_api::Credential;
use linear_api::LinearClient;

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Authenticate with a Linear API key
    Login {
        /// API key (reads from stdin if not provided)
        #[arg(long)]
        token: Option<String>,
    },
    /// Remove stored credentials
    Logout,
    /// Show current authentication status
    Status,
}

impl AuthCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            // These only touch the local config file, not the Linear workspace.
            Self::Login { .. } | Self::Logout | Self::Status => false,
        }
    }
}

pub async fn run(command: &AuthCommand) -> Result<()> {
    match command {
        AuthCommand::Login { token } => login(token.as_deref()).await,
        AuthCommand::Logout => logout(),
        AuthCommand::Status => status().await,
    }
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
    let user = client.viewer().await.context("invalid API key")?;

    let mut config = Config::load()?;
    config.api_key = Some(api_key);
    config.save()?;

    eprintln!("Authenticated as {} ({})", user.display_name, user.email);
    Ok(())
}

fn logout() -> Result<()> {
    let mut config = Config::load()?;
    config.api_key = None;
    config.save()?;
    eprintln!("Logged out.");
    Ok(())
}

async fn status() -> Result<()> {
    eprintln!("Config file: {}", Config::path()?.display());
    let config = Config::load()?;
    match config.resolve_credential() {
        Ok(credential) => {
            let user = match LinearClient::new(&credential) {
                Ok(client) => client.viewer().await,
                Err(e) => Err(e),
            };
            match user {
                Ok(user) => {
                    eprintln!("Authenticated as {} ({})", user.display_name, user.email);
                }
                Err(e) => {
                    eprintln!("Credentials are set but failed to authenticate: {e}");
                }
            }
        }
        Err(e) => {
            eprintln!("{e}");
        }
    }

    Ok(())
}
