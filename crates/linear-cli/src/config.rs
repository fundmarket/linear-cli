use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use linear_api::Credential;
use serde::Deserialize;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use toml::Spanned;

const CONFIG_DIR: &str = "linear-cli";
const CONFIG_FILE: &str = "config.toml";
const ACCESS_TOKEN_VAR: &str = "LINEAR_ACCESS_TOKEN";
const API_KEY_VAR: &str = "LINEAR_API_KEY";
const NOT_AUTHENTICATED: &str =
    "not authenticated — run `linear auth login`, or set LINEAR_API_KEY or LINEAR_ACCESS_TOKEN";

/// A string that is left out of `Debug` output.
#[derive(Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for Secret {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Config {
    pub api_key: Option<Secret>,
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir()
            .context("could not determine config directory")?
            .join(CONFIG_DIR);
        Ok(dir.join(CONFIG_FILE))
    }

    pub fn load() -> Result<Self> {
        Self::load_from(&Self::path()?)
    }

    /// Loads the config to change and save it again. A file that can't be
    /// parsed counts as empty, so that saving replaces it; one that can't be
    /// read is still an error.
    pub fn load_for_update() -> Result<Self> {
        Self::load_for_update_from(&Self::path()?)
    }

    fn load_from(path: &Path) -> Result<Self> {
        match read(path)? {
            Some(content) => Self::parse(&content)
                .with_context(|| format!("failed to parse config at {}", path.display())),
            None => Ok(Self::default()),
        }
    }

    fn load_for_update_from(path: &Path) -> Result<Self> {
        let content = read(path)?.unwrap_or_default();
        Ok(Self::parse(&content).unwrap_or_default())
    }

    /// Parses the content of a config file. Errors give the position and the
    /// problem, but none of the content, which may be a secret.
    fn parse(content: &[u8]) -> Result<Self> {
        // Values are read untyped and checked here, since serde's type errors
        // quote the value they reject.
        #[derive(Deserialize)]
        struct RawConfig {
            api_key: Option<Spanned<toml::Value>>,
        }

        let text = std::str::from_utf8(content)
            .map_err(|e| error_at(content, e.valid_up_to(), "invalid UTF-8"))?;
        // The error's `Display` quotes the offending line, so only its message
        // is used and the error itself is kept out of the chain.
        let raw: RawConfig = toml::from_str(text).map_err(|e| match e.span() {
            Some(span) => error_at(content, span.start, e.message()),
            None => anyhow!("{}", e.message()),
        })?;
        let api_key = match raw.api_key {
            None => None,
            Some(value) => {
                let start = value.span().start;
                match value.into_inner() {
                    toml::Value::String(key) => Some(Secret(key)),
                    _ => return Err(error_at(content, start, "api_key must be a string")),
                }
            }
        };
        Ok(Self { api_key })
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
}

/// The credential from the environment, or else from the config file, which is
/// only read when it is needed.
pub fn load_credential() -> Result<Credential> {
    resolve_credential(
        std::env::var(ACCESS_TOKEN_VAR).ok(),
        std::env::var(API_KEY_VAR).ok(),
        Config::load,
    )
}

/// The content of the file at `path`, or `None` if there is no such file.
fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("failed to read config at {}", path.display())),
    }
}

/// An error for the byte at `offset` in `content`, located by its line and
/// column.
fn error_at(content: &[u8], offset: usize, message: &str) -> anyhow::Error {
    let before = &content[..offset.min(content.len())];
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let column = String::from_utf8_lossy(&before[line_start..])
        .chars()
        .count()
        + 1;
    anyhow!("line {line}, column {column}: {message}")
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
/// after trimming counts as unset. `load_config` is only called when neither
/// `access_token` nor `api_key` is set.
fn resolve_credential(
    access_token: Option<String>,
    api_key: Option<String>,
    load_config: impl FnOnce() -> Result<Config>,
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
        (None, None) => non_empty(load_config()?.api_key.as_ref().map(Secret::expose))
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
            || {
                Ok(Config {
                    api_key: stored_api_key.map(|key| Secret::from(key.to_owned())),
                })
            },
        )
    }

    #[test]
    fn config_is_not_loaded_when_the_environment_has_a_credential() {
        let load = || -> Result<Config> { panic!("loaded the config") };
        let set = || Some("value".to_owned());
        let blank = || Some(" ".to_owned());

        assert!(resolve_credential(set(), None, load).is_ok());
        assert!(resolve_credential(blank(), set(), load).is_ok());
        assert!(resolve_credential(set(), set(), load).is_err());
    }

    #[test]
    fn config_errors_are_reported_without_a_credential_in_the_environment() {
        let error =
            resolve_credential(Some(" ".to_owned()), None, || bail!("broken config")).unwrap_err();
        assert_eq!(error.to_string(), "broken config");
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

    fn parse_error(content: &[u8]) -> String {
        format!("{:?}", Config::parse(content).unwrap_err())
    }

    #[test]
    fn parses_the_saved_format() {
        let config = Config {
            api_key: Some(Secret::from("key".to_owned())),
        };
        let content = toml::to_string_pretty(&config).unwrap();
        assert_eq!(content, "api_key = \"key\"\n");
        assert_eq!(Config::parse(content.as_bytes()).unwrap(), config);
    }

    #[test]
    fn parses_a_file_without_a_key() {
        for content in ["", "other = 1\n"] {
            let config = Config::parse(content.as_bytes()).unwrap();
            assert_eq!(config, Config::default());
        }
    }

    #[test]
    fn syntax_error_gives_position_and_message() {
        let error = parse_error(b"# comment\napi_key = lin_api_SECRET\n");
        assert!(error.starts_with("line 2, column 11: "), "{error}");
        assert!(error.contains("string values must be quoted"), "{error}");
    }

    #[test]
    fn column_counts_characters() {
        let error = parse_error("\"æøå\" = x".as_bytes());
        assert!(error.starts_with("line 1, column 9: "), "{error}");
    }

    #[test]
    fn type_error_gives_position_and_message() {
        assert!(parse_error(b"api_key = 424242").starts_with("line 1, column 11: api_key must be"));
    }

    #[test]
    fn invalid_utf8_gives_position() {
        let error = parse_error(b"api_key = \"SECRET\xff\"");
        assert!(
            error.starts_with("line 1, column 18: invalid UTF-8"),
            "{error}"
        );
    }

    #[test]
    fn parse_errors_do_not_quote_the_content() {
        let cases: &[&[u8]] = &[
            b"api_key = SECRET",
            b"api_key = \"SECRET",
            b"api_key = 'SECRET",
            b"api_key = \"\"\"SECRET",
            b"api_key = \"SECRET\" SECRET",
            b"api_key = \"\\SECRET\"",
            b"api_key = [\"SECRET\"]",
            b"api_key = { SECRET = 1 }",
            b"api_key = 0xSECRET",
            b"api_key = 1979-05-27SECRET",
            b"api_key.SECRET = 1",
            b"[api_key.SECRET]",
            b"[SECRET",
            b"api_key: SECRET",
            b"api_key SECRET",
            b"SECRET",
            b"SECRET = 1\nSECRET = 2",
            b"SECRET = 1\nSECRET.a = 2",
            b"api_key = \"SECRET\"\napi_key = \"SECRET\"",
            b"api_key = \"SECRET\xff\"",
        ];
        for case in cases {
            let error = parse_error(case);
            assert!(!error.contains("SECRET"), "{error}");
        }
        for case in ["424242", "-424242", "424242.5", "[424242]"] {
            let error = parse_error(format!("api_key = {case}").as_bytes());
            assert!(!error.contains("424242"), "{error}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn missing_file_is_an_empty_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join(CONFIG_FILE);

        assert_eq!(Config::load_from(&path).unwrap(), Config::default());
        assert_eq!(
            Config::load_for_update_from(&path).unwrap(),
            Config::default()
        );
    }

    #[cfg(unix)]
    #[test]
    fn malformed_file_can_only_be_loaded_for_update() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE);

        for content in [&b"api_key = SECRET"[..], b"api_key = 1", b"\xff"] {
            fs::write(&path, content).unwrap();
            let error = Config::load_from(&path).unwrap_err();
            assert!(
                error.to_string().contains(&path.display().to_string()),
                "{error}"
            );
            assert_eq!(
                Config::load_for_update_from(&path).unwrap(),
                Config::default()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_an_error() {
        // Reading a directory fails for every user, unlike a file without
        // read permission, which root can read.
        let dir = tempfile::tempdir().unwrap();

        for error in [
            Config::load_from(dir.path()).unwrap_err(),
            Config::load_for_update_from(dir.path()).unwrap_err(),
        ] {
            assert!(error.to_string().contains("failed to read"), "{error}");
        }
    }

    #[test]
    fn debug_hides_the_key() {
        let config = Config::parse(b"api_key = \"SECRET\"").unwrap();
        assert_eq!(
            format!("{config:?}"),
            "Config { api_key: Some(Secret(..)) }"
        );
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
