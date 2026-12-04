use crate::commands::auth::AuthCommand;
use crate::commands::comment::CommentCommand;
use crate::commands::cycle::CycleCommand;
use crate::commands::issue::IssueCommand;
use crate::commands::label::LabelCommand;
use crate::commands::project::ProjectCommand;
use crate::commands::state::StateCommand;
use crate::commands::team::TeamCommand;
use crate::commands::template::TemplateCommand;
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
    /// Manage authentication
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Print the release version (or `dev`) and the git commit hash this binary was built from
    Version,
}
