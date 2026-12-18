use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use linear_api::Credential;
use serde::Deserialize;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

const CONFIG_DIR: &str = "linear-cli";
const CONFIG_FILE: &str = "config.toml";
const ACCESS_TOKEN_VAR: &str = "LINEAR_ACCESS_TOKEN";
const API_KEY_VAR: &str = "LINEAR_API_KEY";
const NOT_AUTHENTICATED: &str =
    "not authenticated — run `linear auth login`, or set LINEAR_API_KEY or LINEAR_ACCESS_TOKEN";

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Config {
    pub api_key: Option<String>,
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir()
            .context("could not determine config directory")?
            .join(CONFIG_DIR);
        Ok(dir.join(CONFIG_FILE))
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(&path)
            .with_context(|| format!("failed to read config at {}", path.display()))?;
        let config: Self = toml::from_str(&content).context("failed to parse config file")?;
        Ok(config)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create config directory {}", parent.display())
            })?;
        }
        let content = toml::to_string_pretty(self).context("failed to serialize config")?;
        write_private(&path, &content)
            .with_context(|| format!("failed to write config to {}", path.display()))?;
        Ok(())
    }

    pub fn resolve_credential(&self) -> Result<Credential> {
        resolve_credential(
            std::env::var(ACCESS_TOKEN_VAR).ok(),
            std::env::var(API_KEY_VAR).ok(),
            self.api_key.as_deref(),
        )
    }
}

/// Writes `content` to `path`, readable and writable only by the owner.
#[cfg(unix)]
fn write_private(path: &Path, content: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::fs::PermissionsExt;

    // `mode` only applies when the file is created, so an existing file is
    // restricted before it is truncated and the content is written.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.set_len(0)?;
    file.write_all(content.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, content: &str) -> io::Result<()> {
    fs::write(path, content)
}

/// Picks the credential to use. Each source is trimmed, and one that is empty
/// after trimming counts as unset.
fn resolve_credential(
    access_token: Option<String>,
    api_key: Option<String>,
    stored_api_key: Option<&str>,
) -> Result<Credential> {
    match (
        non_empty(access_token.as_deref()),
        non_empty(api_key.as_deref()),
    ) {
        (Some(_), Some(_)) => {
            bail!("both {ACCESS_TOKEN_VAR} and {API_KEY_VAR} are set — unset one of them")
        }
        (Some(token), None) => Ok(Credential::AccessToken(token.to_owned())),
        (None, Some(key)) => Ok(Credential::ApiKey(key.to_owned())),
        (None, None) => non_empty(stored_api_key)
            .map(|key| Credential::ApiKey(key.to_owned()))
            .context(NOT_AUTHENTICATED),
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(
        access_token: Option<&str>,
        api_key: Option<&str>,
        stored_api_key: Option<&str>,
    ) -> Result<Credential> {
        resolve_credential(
            access_token.map(str::to_owned),
            api_key.map(str::to_owned),
            stored_api_key,
        )
    }

    #[test]
    fn access_token_from_env() {
        let credential = resolve(Some("token"), None, Some("stored")).unwrap();
        assert!(matches!(credential, Credential::AccessToken(t) if t == "token"));
    }

    #[test]
    fn api_key_from_env_takes_precedence_over_config() {
        let credential = resolve(None, Some("key"), Some("stored")).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "key"));
    }

    #[test]
    fn api_key_from_config() {
        let credential = resolve(None, None, Some("stored")).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "stored"));
    }

    #[test]
    fn both_env_vars_set_is_an_error() {
        let error = resolve(Some("token"), Some("key"), None).unwrap_err();
        assert!(error.to_string().contains("both"));
    }

    #[test]
    fn nothing_set_is_an_error() {
        let error = resolve(None, None, None).unwrap_err();
        assert_eq!(error.to_string(), NOT_AUTHENTICATED);
    }

    #[test]
    fn access_token_from_env_is_trimmed() {
        let credential = resolve(Some(" token\n"), None, None).unwrap();
        assert!(matches!(credential, Credential::AccessToken(t) if t == "token"));
    }

    #[test]
    fn api_key_from_env_is_trimmed() {
        let credential = resolve(None, Some("\tkey \n"), None).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "key"));
    }

    #[test]
    fn api_key_from_config_is_trimmed() {
        let credential = resolve(None, None, Some("stored\n")).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "stored"));
    }

    #[test]
    fn blank_env_var_counts_as_unset() {
        let credential = resolve(Some(" "), Some("key"), Some("stored")).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "key"));

        let credential = resolve(Some(""), Some("\n"), Some("stored")).unwrap();
        assert!(matches!(credential, Credential::ApiKey(k) if k == "stored"));
    }

    #[test]
    fn blank_stored_key_counts_as_unset() {
        let error = resolve(None, None, Some("  ")).unwrap_err();
        assert_eq!(error.to_string(), NOT_AUTHENTICATED);
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    #[test]
    fn write_private_creates_owner_only_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE);

        write_private(&path, "api_key = \"key\"\n").unwrap();

        assert_eq!(mode(&path), 0o600);
        assert_eq!(fs::read_to_string(&path).unwrap(), "api_key = \"key\"\n");
    }

    #[cfg(unix)]
    #[test]
    fn write_private_restricts_existing_file() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE);
        fs::write(&path, "api_key = \"a much longer previous key\"\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        write_private(&path, "api_key = \"key\"\n").unwrap();

        assert_eq!(mode(&path), 0o600);
        assert_eq!(fs::read_to_string(&path).unwrap(), "api_key = \"key\"\n");
    }
}
