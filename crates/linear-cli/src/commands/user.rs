use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::Subcommand;
use linear_api::LinearClient;

const LIST_HELP: &str = r##"--name matches a substring of the name or display name, ignoring case;
--email matches the whole email, ignoring case. Filters combine (AND). Only
active users are listed unless --include-inactive is given. Use the id for
--assignee. Prints a connection; see `linear help` for paging.

Examples:
  linear user list
  linear user list --name "jane" | jq -r '.nodes[0].id'
  linear user list --email jane@example.com
  linear user list --include-inactive
"##;

#[derive(Debug, Subcommand)]
pub enum UserCommand {
    /// List users
    #[command(mut_arg("limit", default_limit("100")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        /// Filter by name or display name (case-insensitive substring)
        #[arg(long)]
        name: Option<String>,
        /// Filter by email (case-insensitive exact match)
        #[arg(long)]
        email: Option<String>,
        /// Include deactivated users
        #[arg(long)]
        include_inactive: bool,
        #[command(flatten)]
        page: Paging,
    },
}

impl UserCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
        }
    }
}

pub async fn run(command: &UserCommand, client: &LinearClient) -> Result<()> {
    match command {
        UserCommand::List {
            name,
            email,
            include_inactive,
            page,
        } => {
            let connection = client
                .users(
                    list_filter(name, email),
                    *include_inactive,
                    page.page_args(),
                )
                .await?;
            print_json(&connection)?;
            Ok(())
        }
    }
}

/// The `UserFilter` for `user list`, or `None` when no filter flag is given.
fn list_filter(name: &Option<String>, email: &Option<String>) -> Option<serde_json::Value> {
    let mut filter = serde_json::Map::new();

    if let Some(name) = name {
        filter.insert(
            "or".into(),
            serde_json::json!([
                { "name": { "containsIgnoreCase": name } },
                { "displayName": { "containsIgnoreCase": name } },
            ]),
        );
    }
    if let Some(email) = email {
        filter.insert("email".into(), serde_json::json!({ "eqIgnoreCase": email }));
    }

    (!filter.is_empty()).then_some(serde_json::Value::Object(filter))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_flags_give_no_filter() {
        assert_eq!(list_filter(&None, &None), None);
    }

    #[test]
    fn name_matches_name_or_display_name() {
        assert_eq!(
            list_filter(&Some("jan".to_owned()), &None),
            Some(json!({
                "or": [
                    { "name": { "containsIgnoreCase": "jan" } },
                    { "displayName": { "containsIgnoreCase": "jan" } },
                ]
            }))
        );
    }

    #[test]
    fn email_matches_ignoring_case() {
        assert_eq!(
            list_filter(&None, &Some("Jane@Example.com".to_owned())),
            Some(json!({ "email": { "eqIgnoreCase": "Jane@Example.com" } }))
        );
    }

    #[test]
    fn name_and_email_combine() {
        assert_eq!(
            list_filter(
                &Some("jan".to_owned()),
                &Some("jane@example.com".to_owned())
            ),
            Some(json!({
                "or": [
                    { "name": { "containsIgnoreCase": "jan" } },
                    { "displayName": { "containsIgnoreCase": "jan" } },
                ],
                "email": { "eqIgnoreCase": "jane@example.com" },
            }))
        );
    }
}
