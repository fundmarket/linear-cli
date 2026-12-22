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

const LINEAR_HELP: &str = r##"Help:
  `linear help <command> [<subcommand>]` (e.g. `linear help issue update`) or
  --help shows a command's options, output and examples. -h shows a summary.

Authentication:
  Credentials are read from, in order:
    1. LINEAR_ACCESS_TOKEN: an OAuth access token, e.g. an app-actor token
       from `linear auth token`. Changes made with it show up as the app.
    2. LINEAR_API_KEY: a personal API key.
    3. The config file written by `linear auth login`. `linear auth status`
       prints its location.
  Setting both variables is an error. Surrounding whitespace is ignored, and
  an empty variable counts as unset.

Output:
  Commands print pretty-printed JSON, except `linear version` and help.
  Team, user, state, label, project, cycle and template IDs are UUIDs: look
  them up with the list and show commands. Issue identifiers (e.g. ENG-123)
  are accepted wherever an issue ID is.

Lists and paging:
  List commands print one page of results as a connection:
    {
      "nodes": [ ... ],
      "pageInfo": {
        "hasNextPage": true,
        "endCursor": "<cursor>",
        "hasPreviousPage": false,
        "startCursor": "<cursor>"
      }
    }
  Read the results from .nodes (e.g. `jq '.nodes[]'`). --limit sets the page
  size (1-250; the default differs per command). When hasNextPage is true,
  pass endCursor to --after to fetch the next page.

  To page backward, pass a cursor to --before; --limit then counts back from
  it. --before and --after can't be combined. Linear returns a backward page
  nearest the cursor first, so startCursor is the node next to the cursor and
  endCursor the one furthest back: pass the startCursor of a page read forward
  to go back from it, then the endCursor of each backward page while
  hasPreviousPage is true.

  Linear only reports hasNextPage when paging forward and hasPreviousPage when
  paging backward; the other is always false. A cursor is only valid for the
  command and filters it was issued under: repeat the same filters (--team,
  --state, ...) when passing --after or --before.

Read-only mode:
  With LINEAR_READONLY=1, commands that change the Linear workspace (creating,
  updating, adding, removing and deleting) fail. Commands that read, and the
  auth commands, still work.

Examples:
  # Page through a team's issues, 100 at a time
  page=$(linear issue list --team ENG --limit 100)
  cursor=$(jq -r '.pageInfo.endCursor' <<<"$page")
  linear issue list --team ENG --limit 100 --after "$cursor"
"##;

const ME_HELP: &str = r##"Output:
  The authenticated user: id, name, displayName, email, active and admin.

Examples:
  linear me
  linear me | jq -r '.id'
"##;

const VERSION_HELP: &str = r##"Output:
  Plain text, not JSON: the version and commit, e.g. `v7 (1a60e1f...)`.

Examples:
  linear version
"##;

#[derive(Debug, Parser)]
#[command(name = "linear", about = "CLI for the Linear API", after_long_help = LINEAR_HELP)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show the authenticated user
    #[command(after_long_help = ME_HELP)]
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
    #[command(after_long_help = VERSION_HELP)]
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

    /// Each command without subcommands, with its path from `linear`.
    fn leaf_commands() -> Vec<(String, clap::Command)> {
        fn walk(command: &clap::Command, path: String, out: &mut Vec<(String, clap::Command)>) {
            let mut subcommands = command
                .get_subcommands()
                .filter(|sub| sub.get_name() != "help")
                .peekable();
            if subcommands.peek().is_none() {
                out.push((path, command.clone()));
                return;
            }
            for sub in subcommands {
                walk(sub, format!("{path} {}", sub.get_name()), out);
            }
        }
        let mut out = Vec::new();
        walk(&Cli::command(), "linear".to_owned(), &mut out);
        out
    }

    /// The commands in the `Examples:` section of `help` that start with
    /// `linear`, with `\` continuations joined and anything after a pipe cut.
    fn examples(help: &str) -> Vec<String> {
        let Some((_, section)) = help.split_once("Examples:\n") else {
            return Vec::new();
        };
        let mut examples = Vec::new();
        let mut current = String::new();
        for line in section.lines() {
            let line = line.trim();
            match line.strip_suffix('\\') {
                Some(start) => current.push_str(start),
                None => {
                    current.push_str(line);
                    examples.push(std::mem::take(&mut current));
                }
            }
        }
        examples
            .into_iter()
            .filter(|example| example.starts_with("linear "))
            .map(|example| match example.split_once(" | ") {
                Some((command, _)) => command.to_owned(),
                None => example,
            })
            .collect()
    }

    /// Splits a shell command on whitespace outside single or double quotes,
    /// dropping the quotes.
    fn shell_words(command: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word = None::<String>;
        let mut quote = None;
        for c in command.chars() {
            match (quote, c) {
                (None, '\'' | '"') => {
                    quote = Some(c);
                    word.get_or_insert_default();
                }
                (Some(q), _) if c == q => quote = None,
                (None, _) if c.is_whitespace() => words.extend(word.take()),
                _ => word.get_or_insert_default().push(c),
            }
        }
        assert_eq!(quote, None, "unclosed quote in {command:?}");
        words.extend(word);
        words
    }

    #[test]
    fn every_command_has_examples() {
        let leaves = leaf_commands();
        assert!(
            leaves
                .iter()
                .any(|(path, _)| path == "linear issue relation add")
        );
        for (path, command) in leaves {
            let help = command
                .get_after_long_help()
                .unwrap_or_else(|| panic!("{path} has no long help"))
                .to_string();
            assert!(
                examples(&help)
                    .iter()
                    .any(|example| example.starts_with(&format!("{path} ")) || *example == path),
                "{path} has no example of itself"
            );
        }
    }

    #[test]
    fn examples_parse() {
        let top_level = Cli::command()
            .get_after_long_help()
            .expect("linear has long help")
            .to_string();
        let helps = leaf_commands()
            .into_iter()
            .filter_map(|(_, command)| command.get_after_long_help().map(ToString::to_string))
            .chain([top_level]);
        let examples: Vec<_> = helps.flat_map(|help| examples(&help)).collect();
        assert!(
            examples.len() > 50,
            "found only {} examples",
            examples.len()
        );
        for example in examples {
            if let Err(err) = Cli::try_parse_from(shell_words(&example)) {
                panic!("example doesn't parse: {example}\n{err}");
            }
        }
    }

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
            (
                &[
                    "auth",
                    "token",
                    "--client-id",
                    "x",
                    "--client-secret",
                    "x",
                    "--scope",
                    "read,write",
                ],
                false,
            ),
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
