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

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use linear_api::LinearClient;
use std::path::Path;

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

/// Matches a team by key, ignoring case.
fn team_filter(key: &str) -> serde_json::Value {
    serde_json::json!({ "key": { "eqIgnoreCase": key } })
}

/// The filter as a query variable, or `None` if it has no conditions.
fn non_empty_filter(
    filter: serde_json::Map<String, serde_json::Value>,
) -> Option<serde_json::Value> {
    (!filter.is_empty()).then_some(serde_json::Value::Object(filter))
}

/// Reads the file at `path`, or stdin if `path` is "-".
pub fn read_text_file(path: &Path) -> Result<String> {
    if path == Path::new("-") {
        std::io::read_to_string(std::io::stdin()).context("failed to read stdin")
    } else {
        std::fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_text_file_reads_a_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert_eq!(
            read_text_file(&path).unwrap(),
            std::fs::read_to_string(&path).unwrap()
        );
    }

    #[test]
    fn read_text_file_names_a_missing_file() {
        let error = read_text_file(Path::new("does/not/exist.md")).unwrap_err();
        assert_eq!(error.to_string(), "failed to read does/not/exist.md");
    }
}
