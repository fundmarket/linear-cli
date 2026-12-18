use crate::commands::auth::AuthCommand;
use crate::commands::comment::CommentCommand;
use crate::commands::cycle::CycleCommand;
use crate::commands::issue::IssueCommand;
use crate::commands::label::LabelCommand;
use crate::commands::project::ProjectCommand;
use crate::commands::state::StateCommand;
use crate::commands::team::TeamCommand;
use crate::commands::template::TemplateCommand;
use crate::commands::user::UserCommand;
use clap::Parser;
use clap::Subcommand;

#[derive(Debug, Parser)]
#[command(name = "linear", about = "CLI for the Linear API")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show the authenticated user
    Me,
    /// Manage issues
    Issue {
        #[command(subcommand)]
        command: Box<IssueCommand>,
    },
    /// Manage projects
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Manage teams
    Team {
        #[command(subcommand)]
        command: TeamCommand,
    },
    /// Manage cycles
    Cycle {
        #[command(subcommand)]
        command: CycleCommand,
    },
    /// Manage comments
    Comment {
        #[command(subcommand)]
        command: CommentCommand,
    },
    /// Manage labels
    Label {
        #[command(subcommand)]
        command: LabelCommand,
    },
    /// Manage workflow states
    State {
        #[command(subcommand)]
        command: StateCommand,
    },
    /// Manage issue templates
    Template {
        #[command(subcommand)]
        command: TemplateCommand,
    },
    /// Manage users
    User {
        #[command(subcommand)]
        command: UserCommand,
    },
    /// Manage authentication
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Print the release version (or `dev`) and the git commit hash this binary was built from
    Version,
}

impl Command {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::Me | Self::Version => false,
            Self::Issue { command } => command.is_write(),
            Self::Project { command } => command.is_write(),
            Self::Team { command } => command.is_write(),
            Self::Cycle { command } => command.is_write(),
            Self::Comment { command } => command.is_write(),
            Self::Label { command } => command.is_write(),
            Self::State { command } => command.is_write(),
            Self::Template { command } => command.is_write(),
            Self::User { command } => command.is_write(),
            Self::Auth { command } => command.is_write(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn list_commands_keep_their_default_limit() {
        let cases: &[(&[&str], &str)] = &[
            (&["issue", "list"], "50"),
            (&["issue", "search"], "20"),
            (&["project", "list"], "50"),
            (&["cycle", "list"], "20"),
            (&["label", "list"], "100"),
            (&["state", "list"], "100"),
            (&["team", "list"], "100"),
            (&["comment", "list"], "50"),
            (&["template", "list"], "50"),
            (&["user", "list"], "100"),
        ];
        let cli = Cli::command();
        for (path, expected) in cases {
            let command = path.iter().fold(&cli, |command, name| {
                command
                    .find_subcommand(name)
                    .unwrap_or_else(|| panic!("no subcommand {name} in {path:?}"))
            });
            let limit = command
                .get_arguments()
                .find(|arg| arg.get_id() == "limit")
                .unwrap_or_else(|| panic!("{path:?} has no --limit"));
            assert_eq!(limit.get_default_values(), [*expected], "{path:?}");
        }
    }

    #[test]
    fn classifies_write_commands() {
        let cases: &[(&[&str], bool)] = &[
            (&["issue", "create", "--team", "ENG", "--title", "x"], true),
            (&["issue", "update", "ENG-1", "--title", "x"], true),
            (
                &["issue", "relation", "add", "ENG-1", "blocks", "ENG-2"],
                true,
            ),
            (
                &[
                    "issue",
                    "relation",
                    "update",
                    "relation-id",
                    "--type",
                    "related",
                ],
                true,
            ),
            (&["issue", "relation", "remove", "relation-id"], true),
            (&["comment", "create", "ENG-1", "--body", "x"], true),
            (&["template", "create", "--name", "x"], true),
            (&["template", "update", "id", "--name", "x"], true),
            (&["template", "delete", "id"], true),
            (&["issue", "list"], false),
            (
                &["issue", "list", "--limit", "250", "--after", "abc"],
                false,
            ),
            (&["issue", "show", "ENG-1"], false),
            (&["issue", "search", "x"], false),
            (&["issue", "relation", "list", "ENG-1"], false),
            (&["comment", "list", "ENG-1"], false),
            (&["template", "list"], false),
            (&["template", "show", "id"], false),
            (&["project", "list"], false),
            (&["project", "show", "id"], false),
            (&["team", "list"], false),
            (&["team", "list", "--limit", "5", "--after", "abc"], false),
            (&["team", "list", "--limit", "5", "--before", "abc"], false),
            (&["team", "show", "ENG"], false),
            (&["cycle", "list"], false),
            (&["cycle", "show", "id"], false),
            (&["label", "list"], false),
            (&["state", "list"], false),
            (&["user", "list"], false),
            (
                &[
                    "user",
                    "list",
                    "--name",
                    "x",
                    "--email",
                    "x",
                    "--include-inactive",
                ],
                false,
            ),
            (&["auth", "login", "--token", "x"], false),
            (&["auth", "logout"], false),
            (&["auth", "status"], false),
            (&["me"], false),
            (&["version"], false),
        ];
        for (args, expected) in cases {
            let cli = Cli::try_parse_from(std::iter::once(&"linear").chain(args.iter()))
                .unwrap_or_else(|err| panic!("failed to parse {args:?}: {err}"));
            assert_eq!(cli.command.is_write(), *expected, "{args:?}");
        }
    }
}
