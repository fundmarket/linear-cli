use crate::config::Config;
use anyhow::Context;
use anyhow::Result;
use clap::Subcommand;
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

pub async fn run(command: &AuthCommand) -> Result<()> {
    match command {
        AuthCommand::Login { token } => login(token.as_deref()).await,
        AuthCommand::Logout => logout(),
        AuthCommand::Status => status().await,
    }
}

async fn login(token: Option<&str>) -> Result<()> {
    let api_key = match token {
        Some(key) => key.to_owned(),
        None => {
            eprintln!("Enter your Linear API key:");
            let mut input = String::new();
            std::io::stdin()
                .read_line(&mut input)
                .context("failed to read from stdin")?;
            input.trim().to_owned()
        }
    };

    if api_key.is_empty() {
        anyhow::bail!("API key cannot be empty");
    }

    // Verify the key works
    let client = LinearClient::new(&api_key);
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
    let config = Config::load()?;
    let api_key = config.resolve_api_key();

    match api_key {
        Ok(key) => {
            let client = LinearClient::new(&key);
            match client.viewer().await {
                Ok(user) => {
                    eprintln!("Authenticated as {} ({})", user.display_name, user.email);
                }
                Err(e) => {
                    eprintln!("API key is set but failed to authenticate: {e}");
                }
            }
        }
        Err(_) => {
            eprintln!("Not authenticated. Run `linear auth login` or set LINEAR_API_KEY.");
        }
    }

    Ok(())
}
