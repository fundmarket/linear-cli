pub mod auth;
pub mod comment;
pub mod cycle;
pub mod issue;
pub mod label;
pub mod me;
pub mod project;
pub mod relation;
pub mod state;
pub mod team;
pub mod template;
pub mod user;

use anyhow::Result;
use anyhow::anyhow;
use linear_api::LinearClient;

/// Resolves a team key (matched case-insensitively by Linear) to the team's ID.
pub async fn resolve_team_id(client: &LinearClient, key: &str) -> Result<String> {
    match client.team(key).await {
        Ok(team) => Ok(team.id),
        Err(linear_api::Error::GraphQl(errors))
            if errors
                .iter()
                .any(|e| e.message.starts_with("Entity not found")) =>
        {
            Err(anyhow!("team `{key}` not found"))
        }
        Err(err) => Err(anyhow::Error::new(err).context(format!("failed to fetch team `{key}`"))),
    }
}
