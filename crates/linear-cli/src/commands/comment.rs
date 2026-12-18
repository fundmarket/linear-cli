use crate::commands::read_text_file;
use crate::output::print_json;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Result;
use clap::ArgGroup;
use clap::Subcommand;
use linear_api::LinearClient;
use linear_api::PageArgs;
use std::path::PathBuf;

const LIST_HELP: &str = r##"Prints a connection; see `linear help` for paging.

Examples:
  linear comment list ENG-123
  linear comment list ENG-123 --limit 10
"##;

const CREATE_HELP: &str = r##"Prints the created comment. --body-file reads multi-line markdown from a
file, or from stdin with "-", without shell quoting.

Examples:
  linear comment create ENG-123 --body "Confirmed fixed on staging."
  linear comment create ENG-123 --body-file comment.md
  printf 'Fixed in #42.\n\nVerified on staging.\n' | linear comment create ENG-123 --body-file -
"##;

#[derive(Debug, Subcommand)]
pub enum CommentCommand {
    /// List comments on an issue
    #[command(mut_arg("limit", default_limit("50")))]
    #[command(after_long_help = LIST_HELP)]
    List {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        #[command(flatten)]
        page: Paging,
    },
    /// Add a comment to an issue
    #[command(group(ArgGroup::new("body_source").args(["body", "body_file"]).required(true)))]
    #[command(after_long_help = CREATE_HELP)]
    Create {
        /// Issue ID or identifier (e.g. ENG-123)
        issue: String,
        /// Comment body (markdown)
        #[arg(long)]
        body: Option<String>,
        /// Read the comment body from a file; "-" reads stdin
        #[arg(long, value_name = "PATH")]
        body_file: Option<PathBuf>,
    },
}

impl CommentCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List { .. } => false,
            Self::Create { .. } => true,
        }
    }
}

pub async fn run(command: &CommentCommand, client: &LinearClient) -> Result<()> {
    match command {
        CommentCommand::List { issue, page } => list(client, issue, page.page_args()).await,
        CommentCommand::Create {
            issue,
            body,
            body_file,
        } => {
            let body = match (body, body_file) {
                (Some(body), _) => body.clone(),
                (None, Some(path)) => read_text_file(path)?,
                (None, None) => unreachable!("clap requires --body or --body-file"),
            };
            create(client, issue, &body).await
        }
    }
}

async fn list(client: &LinearClient, issue: &str, page: PageArgs) -> Result<()> {
    let connection = client.issue_comments(issue, page).await?;
    print_json(&connection)?;
    Ok(())
}

async fn create(client: &LinearClient, issue: &str, body: &str) -> Result<()> {
    let comment = client.create_comment(issue, body).await?;
    print_json(&comment)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use crate::cli::Command;
    use clap::Parser;
    use std::path::Path;

    fn parse_create(args: &[&str]) -> clap::error::Result<CommentCommand> {
        let argv = ["linear", "comment", "create", "ENG-123"]
            .into_iter()
            .chain(args.iter().copied());
        let Command::Comment { command } = Cli::try_parse_from(argv)?.command else {
            panic!("expected comment command");
        };
        Ok(command)
    }

    #[test]
    fn create_takes_body_inline() {
        let CommentCommand::Create {
            body, body_file, ..
        } = parse_create(&["--body", "-"]).unwrap()
        else {
            panic!("expected comment create command");
        };
        assert_eq!(body.as_deref(), Some("-"));
        assert_eq!(body_file, None);
    }

    #[test]
    fn create_takes_body_from_a_file() {
        let CommentCommand::Create {
            body, body_file, ..
        } = parse_create(&["--body-file", "-"]).unwrap()
        else {
            panic!("expected comment create command");
        };
        assert_eq!(body, None);
        assert_eq!(body_file.as_deref(), Some(Path::new("-")));
    }

    #[test]
    fn create_requires_a_body() {
        assert!(parse_create(&[]).is_err());
    }

    #[test]
    fn create_rejects_body_and_body_file_together() {
        assert!(parse_create(&["--body", "text", "--body-file", "body.md"]).is_err());
    }
}
