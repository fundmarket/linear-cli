use crate::commands::non_empty_filter;
use crate::commands::read_text_file;
use crate::commands::relation::RelationCommand;
use crate::commands::resolve_team_id;
use crate::commands::team_filter;
use crate::output::print_json;
use crate::output::print_line;
use crate::paging::Paging;
use crate::paging::default_limit;
use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use clap::ArgGroup;
use clap::Args;
use clap::Subcommand;
use linear_api::ISSUE_BATCH_UPDATE_LIMIT;
use linear_api::Issue;
use linear_api::IssueCreateInput;
use linear_api::IssueRef;
use linear_api::IssueUpdateInput;
use linear_api::LinearClient;
use linear_api::PageArgs;
use linear_api::Patch;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;

const LIST_HELP: &str = r##"Filters combine (AND). --team and --state match exactly and --assignee and
--project match a substring, all ignoring case; --assignee me matches the
authenticated user. --label matches issues with a label of that name,
ignoring case. Prints a connection; see `linear help` for paging.

Examples:
  linear issue list --team ENG
  linear issue list --assignee me --state "In Progress"
  linear issue list --assignee "Jane"
  linear issue list --project "Q2 Launch" --label bug
  linear issue list --team ENG --limit 100 | jq -r '.nodes[].identifier'
"##;

const SHOW_HELP: &str = r##"Prints the issue as JSON. With --field, prints only the named fields as
plain values, each on its own line; a null field prints an empty line. Field
names may be snake_case or camelCase. An unknown field is an error, and
nothing is printed.

Examples:
  linear issue show ENG-123
  linear issue show ENG-123 --field title
  linear issue show ENG-123 --field estimate --field title
  # The git branch name for the issue
  linear issue show ENG-123 --field branch_name
"##;

const CREATE_HELP: &str = r##"Prints the created issue. --assignee, --state, --labels and --project take
IDs: look them up with `linear user list`, `linear state list`, `linear label
list` and `linear project list`. --description-file reads multi-line
markdown from a file, or from stdin with "-", without shell quoting.

Examples:
  linear issue create --title "Fix login redirect" --team ENG
  linear issue create --title "Add dark mode" --team DESIGN \
    --description "Support prefers-color-scheme" --priority 2 \
    --assignee me --labels <label-id1>,<label-id2> \
    --estimate 3 --due-date 2026-05-01 --parent ENG-100
  linear issue create --title "Add dark mode" --team DESIGN --description-file description.md
  printf '## Summary\n\nSupport dark mode.\n' | linear issue create --title "Add dark mode" --team DESIGN --description-file -
  # Capture the new issue's identifier, e.g. to add relations with `linear issue relation add`
  id=$(linear issue create --title "..." --team ENG | jq -r '.identifier')
"##;

const UPDATE_HELP: &str = r##"At least one option is required. Fields not passed are left unchanged;
"none" clears a field. --labels replaces all labels, while --add-labels and
--remove-labels change the existing set. --state takes a state ID: look it
up with `linear state list`.

With one ID, prints the updated issue. With several IDs, or "-" to read
whitespace-separated IDs from stdin, prints a JSON array of the updated
issues, even if stdin held a single ID. Several issues can't take --title,
--description or --description-file, and take --state only if they are all
in the same team, since state IDs are per team.

Several issues are sent 50 per request. If a request fails, no more are sent
and the error lists the issues under "updated", "not updated" or "may have
been updated" (the failed request), and "not sent". "May have been updated"
means the outcome is unknown, e.g. after a timeout: check those issues before
relying on either outcome.

Examples:
  linear issue update ENG-123 --title "New title"
  linear issue update ENG-123 --description-file description.md
  linear issue update ENG-123 --priority 1 --assignee me
  linear issue update ENG-123 --add-labels <label-id> --remove-labels <label-id>
  linear issue update ENG-123 --parent ENG-100
  linear issue update ENG-123 --parent none --assignee none --estimate none --due-date none
  linear issue update ENG-1 ENG-2 ENG-3 --priority 2
  linear issue list --team ENG --label stale | jq -r '.nodes[].identifier' | linear issue update - --priority 4
  # Move issues to a named state; check that the lookup isn't null first
  state=$(linear state list --team ENG --name "In Review" | jq -r '.nodes[0].id')
  linear issue update ENG-123 --state "$state"
  # Complete issues: a team can have several completed states, so pick one by name
  state=$(linear state list --team ENG --type completed --name "Done" | jq -r '.nodes[0].id')
  linear issue update ENG-123 ENG-124 --state "$state"
"##;

const SEARCH_HELP: &str = r##"Full-text search across all issues. Prints a connection; see `linear help`
for paging.

Examples:
  linear issue search "auth token expiry"
  linear issue search "payment" --limit 5
"##;

#[derive(Debug, Subcommand)]
pub enum IssueCommand {
    /// List issues
    #[command(after_long_help = LIST_HELP)]
    #[command(mut_arg("limit", default_limit("50")))]
    List(ListArgs),
    /// Show issue details
    #[command(after_long_help = SHOW_HELP)]
    Show {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
        /// Show only specific field(s)
        #[arg(long)]
        field: Vec<String>,
    },
    /// Create a new issue
    #[command(after_long_help = CREATE_HELP)]
    Create(CreateArgs),
    /// Update one or more existing issues
    ///
    /// With more than one ID, or with "-", every issue gets the same update
    /// and the output is a JSON array.
    #[command(group = ArgGroup::new("changes").args([
        "title",
        "description",
        "description_file",
        "assignee",
        "state",
        "priority",
        "estimate",
        "due_date",
        "labels",
        "add_labels",
        "remove_labels",
        "parent",
    ]).multiple(true).required(true))]
    #[command(after_long_help = UPDATE_HELP)]
    Update {
        /// Issue IDs or identifiers (e.g. ENG-123); "-" reads whitespace-separated IDs from stdin
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
        /// New title
        #[arg(long)]
        title: Option<String>,
        /// New description (markdown)
        #[arg(long)]
        description: Option<String>,
        /// Read the new description from a file; "-" reads stdin
        #[arg(long, value_name = "PATH", conflicts_with = "description")]
        description_file: Option<PathBuf>,
        /// New assignee user ID, "me" for the authenticated user, or "none" to unassign
        #[arg(long, value_name = "ID", value_parser = parse_assignee_patch)]
        assignee: Option<Patch<Assignee>>,
        /// New workflow state ID
        #[arg(long)]
        state: Option<String>,
        /// New priority (0=none, 1=urgent, 2=high, 3=medium, 4=low)
        #[arg(long, value_parser = clap::value_parser!(i32).range(0..=4))]
        priority: Option<i32>,
        /// New estimate (story points), or "none" to remove the estimate
        #[arg(long, value_parser = parse_estimate)]
        estimate: Option<Patch<i32>>,
        /// New due date (YYYY-MM-DD), or "none" to remove the due date
        #[arg(long, value_name = "DATE", value_parser = parse_string_patch)]
        due_date: Option<Patch<String>>,
        /// Label IDs to set, replacing existing labels (comma-separated)
        #[arg(long, value_delimiter = ',', conflicts_with_all = ["add_labels", "remove_labels"])]
        labels: Vec<String>,
        /// Label IDs to add (comma-separated)
        #[arg(long, value_delimiter = ',')]
        add_labels: Vec<String>,
        /// Label IDs to remove (comma-separated)
        #[arg(long, value_delimiter = ',')]
        remove_labels: Vec<String>,
        /// New parent issue ID or identifier, or "none" to remove the parent
        #[arg(long, value_name = "ID", value_parser = parse_string_patch)]
        parent: Option<Patch<String>>,
    },
    /// Search issues by text
    #[command(after_long_help = SEARCH_HELP)]
    #[command(mut_arg("limit", default_limit("20")))]
    Search {
        /// Search query
        query: String,
        #[command(flatten)]
        page: Paging,
    },
    /// Manage issue relations (blocks, duplicate, related, similar)
    Relation {
        #[command(subcommand)]
        command: RelationCommand,
    },
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Filter by team key (e.g. ENG)
    #[arg(long)]
    pub team: Option<String>,
    /// Filter by assignee (user display name, or "me")
    #[arg(long)]
    pub assignee: Option<String>,
    /// Filter by workflow state name
    #[arg(long)]
    pub state: Option<String>,
    /// Filter by label name
    #[arg(long)]
    pub label: Option<String>,
    /// Filter by project name
    #[arg(long)]
    pub project: Option<String>,
    #[command(flatten)]
    pub page: Paging,
}

#[derive(Debug, Args)]
pub struct CreateArgs {
    /// Issue title
    #[arg(long)]
    pub title: String,
    /// Team key (e.g. ENG)
    #[arg(long)]
    pub team: String,
    /// Description (markdown)
    #[arg(long)]
    pub description: Option<String>,
    /// Read the description from a file; "-" reads stdin
    #[arg(long, value_name = "PATH", conflicts_with = "description")]
    pub description_file: Option<PathBuf>,
    /// Assignee user ID, or "me" for the authenticated user
    #[arg(long, value_name = "ID", value_parser = parse_assignee)]
    pub assignee: Option<Assignee>,
    /// Workflow state ID
    #[arg(long)]
    pub state: Option<String>,
    /// Priority (0=none, 1=urgent, 2=high, 3=medium, 4=low)
    #[arg(long, value_parser = clap::value_parser!(i32).range(0..=4))]
    pub priority: Option<i32>,
    /// Label IDs (comma-separated)
    #[arg(long, value_delimiter = ',')]
    pub labels: Vec<String>,
    /// Project ID
    #[arg(long)]
    pub project: Option<String>,
    /// Estimate (story points)
    #[arg(long)]
    pub estimate: Option<i32>,
    /// Due date (YYYY-MM-DD)
    #[arg(long)]
    pub due_date: Option<String>,
    /// Parent issue ID or identifier
    #[arg(long)]
    pub parent: Option<String>,
}

impl IssueCommand {
    /// Whether the command modifies the Linear workspace, which read-only mode forbids.
    pub fn is_write(&self) -> bool {
        match self {
            Self::List(_) | Self::Show { .. } | Self::Search { .. } => false,
            Self::Create(_) | Self::Update { .. } => true,
            Self::Relation { command } => command.is_write(),
        }
    }
}

pub async fn run(command: &IssueCommand, client: &LinearClient) -> Result<()> {
    match command {
        IssueCommand::List(args) => list(client, args).await,
        IssueCommand::Show { id, field } => show(client, id, field).await,
        IssueCommand::Create(args) => create(client, args).await,
        IssueCommand::Update {
            ids,
            title,
            description,
            description_file,
            assignee,
            state,
            priority,
            estimate,
            due_date,
            labels,
            add_labels,
            remove_labels,
            parent,
        } => {
            check_stdin_read_once(ids, description_file.as_deref())?;
            let targets = targets(ids, read_stdin)?;
            if matches!(targets, Targets::Batch(_))
                && (title.is_some() || description.is_some() || description_file.is_some())
            {
                bail!(
                    "--title, --description and --description-file can only be used with a single issue"
                );
            }
            let description = match description_file {
                Some(path) => Some(read_text_file(path)?),
                None => description.clone(),
            };
            let assignee_id = match assignee {
                Some(Patch::Set(assignee)) => Patch::Set(assignee.resolve(client).await?),
                Some(Patch::Clear) => Patch::Clear,
                Some(Patch::Keep) | None => Patch::Keep,
            };
            let input = IssueUpdateInput {
                title: title.clone(),
                description,
                assignee_id,
                state_id: state.clone(),
                priority: *priority,
                estimate: estimate.clone().unwrap_or_default(),
                due_date: due_date.clone().unwrap_or_default(),
                label_ids: non_empty(labels),
                added_label_ids: non_empty(add_labels),
                removed_label_ids: non_empty(remove_labels),
                parent_id: parent.clone().unwrap_or_default(),
            };
            update(client, targets, input).await
        }
        IssueCommand::Search { query, page } => search(client, query, page.page_args()).await,
        IssueCommand::Relation { command } => crate::commands::relation::run(command, client).await,
    }
}

async fn list(client: &LinearClient, args: &ListArgs) -> Result<()> {
    let filter = list_filter(
        args.team.as_deref(),
        args.assignee.as_deref(),
        args.state.as_deref(),
        args.label.as_deref(),
        args.project.as_deref(),
    );
    let connection = client.issues(filter, args.page.page_args()).await?;
    print_json(&connection)?;
    Ok(())
}

/// The `IssueFilter` for `issue list`, or `None` when no filter flag is given.
fn list_filter(
    team: Option<&str>,
    assignee: Option<&str>,
    state: Option<&str>,
    label: Option<&str>,
    project: Option<&str>,
) -> Option<serde_json::Value> {
    let mut filter = serde_json::Map::new();

    if let Some(team) = team {
        filter.insert("team".into(), team_filter(team));
    }
    if let Some(assignee) = assignee {
        if assignee == "me" {
            filter.insert(
                "assignee".into(),
                serde_json::json!({ "isMe": { "eq": true } }),
            );
        } else {
            filter.insert(
                "assignee".into(),
                serde_json::json!({ "displayName": { "containsIgnoreCase": assignee } }),
            );
        }
    }
    if let Some(state) = state {
        filter.insert(
            "state".into(),
            serde_json::json!({ "name": { "eqIgnoreCase": state } }),
        );
    }
    if let Some(label) = label {
        filter.insert(
            "labels".into(),
            serde_json::json!({ "some": { "name": { "eqIgnoreCase": label } } }),
        );
    }
    if let Some(project) = project {
        filter.insert(
            "project".into(),
            serde_json::json!({ "name": { "containsIgnoreCase": project } }),
        );
    }

    non_empty_filter(filter)
}

async fn show(client: &LinearClient, id: &str, fields: &[String]) -> Result<()> {
    let issue = client.issue(id).await?;
    if fields.is_empty() {
        return print_json(&issue);
    }

    let issue = serde_json::to_value(&issue).context("failed to serialize issue")?;
    print_line(&field_lines(&issue, fields)?)
}

/// The values of `fields`, each on its own line; null is an empty line, so that
/// the values after it stay on the lines a caller expects them on.
fn field_lines(issue: &serde_json::Value, fields: &[String]) -> Result<String> {
    let values = fields
        .iter()
        .map(|field| match lookup_field(issue, field) {
            Some(serde_json::Value::String(s)) => Ok(s.clone()),
            Some(serde_json::Value::Null) => Ok(String::new()),
            Some(v) => Ok(v.to_string()),
            None => bail!("unknown field: {field}"),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(values.join("\n"))
}

async fn create(client: &LinearClient, args: &CreateArgs) -> Result<()> {
    let description = match &args.description_file {
        Some(path) => Some(read_text_file(path)?),
        None => args.description.clone(),
    };
    let team_id = resolve_team_id(client, &args.team).await?;
    let assignee_id = match &args.assignee {
        Some(assignee) => Some(assignee.resolve(client).await?),
        None => None,
    };

    let input = IssueCreateInput {
        team_id,
        title: Some(args.title.clone()),
        description,
        assignee_id,
        state_id: args.state.clone(),
        priority: args.priority,
        label_ids: non_empty(&args.labels),
        project_id: args.project.clone(),
        estimate: args.estimate,
        due_date: args.due_date.clone(),
        parent_id: args.parent.clone(),
    };

    let issue = client.create_issue(input).await?;
    print_json(&issue)?;
    Ok(())
}

/// The issues a command applies to.
#[derive(Debug, PartialEq, Eq)]
enum Targets {
    /// A single ID given as the only argument; output is one object.
    Single(String),
    /// Several IDs, or IDs read from stdin; output is an array.
    Batch(Vec<String>),
}

/// Expands "-" into the whitespace-separated IDs read by `read_stdin`.
fn targets(ids: &[String], read_stdin: impl FnOnce() -> Result<String>) -> Result<Targets> {
    if let [id] = ids
        && id != "-"
    {
        return Ok(Targets::Single(id.clone()));
    }

    let stdin_count = ids.iter().filter(|id| *id == "-").count();
    if stdin_count > 1 {
        bail!("\"-\" can only be given once");
    }
    let stdin = if stdin_count == 1 {
        read_stdin()?
    } else {
        String::new()
    };

    let mut expanded = Vec::new();
    for id in ids {
        if id == "-" {
            expanded.extend(stdin.split_whitespace().map(String::from));
        } else {
            expanded.push(id.clone());
        }
    }
    if expanded.is_empty() {
        bail!("no issue IDs given");
    }
    Ok(Targets::Batch(expanded))
}

/// Rejects "-" among the issue IDs together with `--description-file -`,
/// since both would read stdin.
fn check_stdin_read_once(ids: &[String], description_file: Option<&Path>) -> Result<()> {
    if ids.iter().any(|id| id == "-") && description_file == Some(Path::new("-")) {
        bail!(
            "\"-\" can't be given both as an issue ID and to --description-file: both read stdin"
        );
    }
    Ok(())
}

fn read_stdin() -> Result<String> {
    std::io::read_to_string(std::io::stdin()).context("failed to read issue IDs from stdin")
}

fn non_empty(values: &[String]) -> Option<Vec<String>> {
    (!values.is_empty()).then(|| values.to_vec())
}

async fn update(client: &LinearClient, targets: Targets, input: IssueUpdateInput) -> Result<()> {
    let ids = match targets {
        Targets::Single(id) => {
            let issue = client.update_issue(&id, input).await?;
            return print_json(&issue);
        }
        Targets::Batch(ids) => ids,
    };

    let issues = resolve_unique(client, &ids).await?;
    if input.state_id.is_some() {
        let keys = team_keys(&issues);
        if keys.len() > 1 {
            bail!(
                "--state takes a state from one team, but the issues are in {}",
                keys.join(", ")
            );
        }
    }

    let updated = update_in_batches(client, &issues, &input).await?;
    print_json(&updated)
}

/// Resolves IDs to UUIDs, dropping repeats of the same issue.
async fn resolve_unique(client: &LinearClient, ids: &[String]) -> Result<Vec<IssueRef>> {
    let mut seen = HashSet::new();
    Ok(client
        .resolve_issues(ids)
        .await?
        .into_iter()
        .filter(|issue| seen.insert(issue.id.clone()))
        .collect())
}

/// The keys of the issues' teams, in order of first appearance.
fn team_keys(issues: &[IssueRef]) -> Vec<&str> {
    let mut keys: Vec<&str> = Vec::new();
    for issue in issues {
        if !keys.contains(&issue.team.key.as_str()) {
            keys.push(&issue.team.key);
        }
    }
    keys
}

/// Applies the update to the issues, at most [`ISSUE_BATCH_UPDATE_LIMIT`]
/// per request.
///
/// Requests are separate, so a failure leaves earlier issues updated; see
/// [`batch_failure_message`] for how the error reports that.
async fn update_in_batches(
    client: &LinearClient,
    issues: &[IssueRef],
    input: &IssueUpdateInput,
) -> Result<Vec<Issue>> {
    let mut updated = Vec::new();
    let mut sent = 0;
    for chunk in issues.chunks(ISSUE_BATCH_UPDATE_LIMIT) {
        let ids: Vec<String> = chunk.iter().map(|issue| issue.id.clone()).collect();
        match client.batch_update_issues(&ids, input).await {
            Ok(issues) => {
                updated.extend(issues);
                sent += chunk.len();
            }
            Err(error) => {
                let (done, rest) = issues.split_at(sent);
                let (failed, unsent) = rest.split_at(chunk.len());
                let message = batch_failure_message(done, failed, unsent, outcome(&error));
                return Err(anyhow::Error::new(error).context(message));
            }
        }
    }
    Ok(updated)
}

/// Whether a failed batch update may have changed issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// None of the batch's issues were updated.
    NotApplied,
    /// Any of the batch's issues may have been updated.
    Unknown,
}

/// What `error`, returned for a batch update, says about the batch's issues.
fn outcome(error: &linear_api::Error) -> Outcome {
    use linear_api::Error;

    match error {
        // Without a connection, or a valid request, nothing was sent.
        Error::Http(error) if error.is_connect() || error.is_builder() => Outcome::NotApplied,
        Error::InvalidCredential | Error::OAuth(_) => Outcome::NotApplied,
        // An error without a path rejects the request before the mutation
        // runs. One with a path was raised while running it or while reading
        // the updated issues, and Linear doesn't document batches as atomic.
        Error::GraphQl(errors)
            if !errors.is_empty() && errors.iter().all(|error| error.path.is_empty()) =>
        {
            Outcome::NotApplied
        }
        // Either no usable answer came back for a request that was sent, or
        // the mutation reported failure, which doesn't rule out a partly
        // applied batch.
        Error::Http(_)
        | Error::GraphQl(_)
        | Error::MutationFailed(_)
        | Error::Deserialize(_)
        | Error::MissingEntity { .. }
        | Error::NoData
        | Error::UnexpectedResponse { .. } => Outcome::Unknown,
    }
}

/// Describes which issues were updated when a batch fails: those in earlier
/// batches (`updated`), in the failed batch, and in later batches (`unsent`).
/// Empty groups are left out.
fn batch_failure_message(
    updated: &[IssueRef],
    failed: &[IssueRef],
    unsent: &[IssueRef],
    outcome: Outcome,
) -> String {
    let failed_label = match outcome {
        Outcome::NotApplied => "not updated",
        Outcome::Unknown => "may have been updated",
    };
    [
        ("updated", updated),
        (failed_label, failed),
        ("not sent", unsent),
    ]
    .into_iter()
    .filter(|(_, issues)| !issues.is_empty())
    .map(|(label, issues)| {
        let identifiers: Vec<&str> = issues
            .iter()
            .map(|issue| issue.identifier.as_str())
            .collect();
        format!("{label}: {}", identifiers.join(", "))
    })
    .collect::<Vec<_>>()
    .join("; ")
}

async fn search(client: &LinearClient, query: &str, page: PageArgs) -> Result<()> {
    let connection = client.search_issues(query, page).await?;
    print_json(&connection)?;
    Ok(())
}

/// The user given to `--assignee`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assignee {
    /// The authenticated user.
    Me,
    /// A user ID.
    Id(String),
}

impl Assignee {
    /// The user ID, looking up the authenticated user for [`Assignee::Me`].
    async fn resolve(&self, client: &LinearClient) -> Result<String> {
        match self {
            Self::Me => Ok(client.viewer().await?.id),
            Self::Id(id) => Ok(id.clone()),
        }
    }
}

/// Matches "me" case-sensitively, as `issue list --assignee` does.
fn parse_assignee(value: &str) -> Result<Assignee, std::convert::Infallible> {
    Ok(if value == "me" {
        Assignee::Me
    } else {
        Assignee::Id(value.to_owned())
    })
}

/// Parses "none" as [`Patch::Clear`], and any other value with `parse`.
///
/// `issue update` flags for nullable fields take "none" to clear the field.
fn none_or<T, E>(value: &str, parse: impl FnOnce(&str) -> Result<T, E>) -> Result<Patch<T>, E> {
    if value == "none" {
        Ok(Patch::Clear)
    } else {
        parse(value).map(Patch::Set)
    }
}

fn parse_string_patch(value: &str) -> Result<Patch<String>, std::convert::Infallible> {
    none_or(value, |value| Ok(value.to_owned()))
}

fn parse_assignee_patch(value: &str) -> Result<Patch<Assignee>, std::convert::Infallible> {
    none_or(value, parse_assignee)
}

fn parse_estimate(value: &str) -> Result<Patch<i32>, String> {
    none_or(value, |value| {
        value
            .parse()
            .map_err(|_| "expected a whole number or \"none\"".to_owned())
    })
}

/// The field of `issue` named `name`, or failing that, named `name` converted
/// from `snake_case` to `camelCase`.
fn lookup_field<'a>(issue: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    issue.get(name).or_else(|| issue.get(to_camel_case(name)))
}

fn to_camel_case(s: &str) -> String {
    let mut result = String::new();
    let mut capitalize_next = false;
    for c in s.chars() {
        if c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            result.push(c);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use crate::cli::Command;
    use clap::CommandFactory;
    use clap::Parser;
    use linear_api::Credential;
    use mock_server::MockServer;
    use mock_server::REFUSING_URL;
    use mock_server::Reply;
    use serde_json::json;
    use std::ops::RangeInclusive;

    fn parse_update_parent(args: &[&str]) -> Option<Patch<String>> {
        let argv = ["linear", "issue", "update", "ENG-123"]
            .into_iter()
            .chain(args.iter().copied());
        let cli = Cli::try_parse_from(argv).unwrap();
        let Command::Issue { command } = cli.command else {
            panic!("expected issue command");
        };
        let IssueCommand::Update { parent, .. } = *command else {
            panic!("expected issue update command");
        };
        parent
    }

    fn parse_issue(args: &[&str]) -> IssueCommand {
        let argv = ["linear", "issue"].into_iter().chain(args.iter().copied());
        let cli = Cli::try_parse_from(argv).unwrap();
        let Command::Issue { command } = cli.command else {
            panic!("expected issue command");
        };
        *command
    }

    fn parse_create_assignee(args: &[&str]) -> Option<Assignee> {
        let argv = ["create", "--title", "T", "--team", "ENG"]
            .into_iter()
            .chain(args.iter().copied())
            .collect::<Vec<_>>();
        let IssueCommand::Create(CreateArgs { assignee, .. }) = parse_issue(&argv) else {
            panic!("expected issue create command");
        };
        assignee
    }

    fn parse_update(args: &[&str]) -> IssueCommand {
        let argv = ["update", "ENG-123"]
            .into_iter()
            .chain(args.iter().copied())
            .collect::<Vec<_>>();
        parse_issue(&argv)
    }

    fn parse_update_assignee(args: &[&str]) -> Option<Patch<Assignee>> {
        let IssueCommand::Update { assignee, .. } = parse_update(args) else {
            panic!("expected issue update command");
        };
        assignee
    }

    fn parse_update_estimate(args: &[&str]) -> Option<Patch<i32>> {
        let IssueCommand::Update { estimate, .. } = parse_update(args) else {
            panic!("expected issue update command");
        };
        estimate
    }

    fn parse_update_due_date(args: &[&str]) -> Option<Patch<String>> {
        let IssueCommand::Update { due_date, .. } = parse_update(args) else {
            panic!("expected issue update command");
        };
        due_date
    }

    #[test]
    fn update_assignee_none_unassigns() {
        assert_eq!(
            parse_update_assignee(&["--assignee", "none"]),
            Some(Patch::Clear)
        );
    }

    #[test]
    fn update_estimate_accepts_a_whole_number() {
        assert_eq!(
            parse_update_estimate(&["--estimate", "5"]),
            Some(Patch::Set(5))
        );
    }

    #[test]
    fn update_estimate_none_clears_estimate() {
        assert_eq!(
            parse_update_estimate(&["--estimate", "none"]),
            Some(Patch::Clear)
        );
    }

    #[test]
    fn update_estimate_rejects_other_values() {
        let argv = ["linear", "issue", "update", "ENG-123", "--estimate"];
        for value in ["1.5", "None", "x"] {
            assert!(Cli::try_parse_from(argv.into_iter().chain([value])).is_err());
        }
    }

    #[test]
    fn priority_must_be_between_0_and_4() {
        let commands: [&[&str]; 2] = [
            &["linear", "issue", "create", "--title", "T", "--team", "ENG"],
            &["linear", "issue", "update", "ENG-123"],
        ];
        for command in commands {
            let parse = |value: &str| {
                let priority = format!("--priority={value}");
                Cli::try_parse_from(command.iter().copied().chain([priority.as_str()])).map(|_| ())
            };
            for value in ["0", "1", "2", "3", "4"] {
                assert!(parse(value).is_ok(), "{command:?} {value}");
            }
            for value in ["-1", "5", "none"] {
                assert!(parse(value).is_err(), "{command:?} {value}");
            }
        }
    }

    #[test]
    fn update_without_estimate_leaves_it_unchanged() {
        assert_eq!(parse_update_estimate(&["--title", "T"]), None);
    }

    #[test]
    fn update_due_date_accepts_a_date() {
        assert_eq!(
            parse_update_due_date(&["--due-date", "2026-06-01"]),
            Some(Patch::Set("2026-06-01".to_owned()))
        );
    }

    #[test]
    fn update_due_date_none_clears_due_date() {
        assert_eq!(
            parse_update_due_date(&["--due-date", "none"]),
            Some(Patch::Clear)
        );
    }

    #[test]
    fn create_assignee_me_is_the_viewer() {
        assert_eq!(
            parse_create_assignee(&["--assignee", "me"]),
            Some(Assignee::Me)
        );
    }

    #[test]
    fn create_assignee_accepts_a_user_id() {
        assert_eq!(
            parse_create_assignee(&["--assignee", "user-1"]),
            Some(Assignee::Id("user-1".to_owned()))
        );
    }

    #[test]
    fn update_assignee_me_is_the_viewer() {
        assert_eq!(
            parse_update_assignee(&["--assignee", "me"]),
            Some(Patch::Set(Assignee::Me))
        );
    }

    #[test]
    fn update_assignee_me_is_case_sensitive() {
        assert_eq!(
            parse_update_assignee(&["--assignee", "Me"]),
            Some(Patch::Set(Assignee::Id("Me".to_owned())))
        );
    }

    #[test]
    fn update_without_assignee_leaves_it_unchanged() {
        assert_eq!(parse_update_assignee(&["--title", "T"]), None);
    }

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| (*v).to_owned()).collect()
    }

    fn no_stdin() -> Result<String> {
        panic!("stdin should not be read")
    }

    #[test]
    fn one_id_is_a_single_target() {
        assert_eq!(
            targets(&ids(&["ENG-1"]), no_stdin).unwrap(),
            Targets::Single("ENG-1".to_owned())
        );
    }

    #[test]
    fn several_ids_are_a_batch() {
        assert_eq!(
            targets(&ids(&["ENG-1", "ENG-2"]), no_stdin).unwrap(),
            Targets::Batch(ids(&["ENG-1", "ENG-2"]))
        );
    }

    #[test]
    fn dash_reads_ids_from_stdin_in_place() {
        assert_eq!(
            targets(&ids(&["ENG-1", "-", "ENG-4"]), || Ok(
                "ENG-2\n ENG-3\n\n".to_owned()
            ))
            .unwrap(),
            Targets::Batch(ids(&["ENG-1", "ENG-2", "ENG-3", "ENG-4"]))
        );
    }

    #[test]
    fn dash_alone_is_a_batch_even_with_one_id() {
        assert_eq!(
            targets(&ids(&["-"]), || Ok("ENG-1\n".to_owned())).unwrap(),
            Targets::Batch(ids(&["ENG-1"]))
        );
    }

    #[test]
    fn empty_stdin_is_an_error() {
        assert!(targets(&ids(&["-"]), || Ok(String::new())).is_err());
    }

    #[test]
    fn dash_twice_is_an_error() {
        assert!(targets(&ids(&["-", "-"]), || Ok(String::new())).is_err());
    }

    #[test]
    fn stdin_for_ids_and_description_is_an_error() {
        let error = check_stdin_read_once(&ids(&["-"]), Some(Path::new("-"))).unwrap_err();
        assert!(error.to_string().contains("both read stdin"));
    }

    #[test]
    fn stdin_for_ids_or_description_alone_is_allowed() {
        assert!(check_stdin_read_once(&ids(&["-"]), Some(Path::new("body.md"))).is_ok());
        assert!(check_stdin_read_once(&ids(&["-"]), None).is_ok());
        assert!(check_stdin_read_once(&ids(&["ENG-1"]), Some(Path::new("-"))).is_ok());
    }

    #[test]
    fn update_takes_description_from_a_file() {
        let IssueCommand::Update {
            description,
            description_file,
            ..
        } = parse_update(&["--description-file", "-"])
        else {
            panic!("expected issue update command");
        };
        assert_eq!(description, None);
        assert_eq!(description_file.as_deref(), Some(Path::new("-")));
    }

    #[test]
    fn update_keeps_a_dash_description_literal() {
        let IssueCommand::Update {
            description,
            description_file,
            ..
        } = parse_update(&["--description", "-"])
        else {
            panic!("expected issue update command");
        };
        assert_eq!(description.as_deref(), Some("-"));
        assert_eq!(description_file, None);
    }

    #[test]
    fn update_rejects_description_and_description_file_together() {
        let argv = [
            "linear",
            "issue",
            "update",
            "ENG-123",
            "--description",
            "text",
            "--description-file",
            "body.md",
        ];
        assert!(Cli::try_parse_from(argv).is_err());
    }

    #[test]
    fn create_rejects_description_and_description_file_together() {
        let argv = [
            "linear",
            "issue",
            "create",
            "--title",
            "T",
            "--team",
            "ENG",
            "--description",
            "text",
            "--description-file",
            "body.md",
        ];
        assert!(Cli::try_parse_from(argv).is_err());
    }

    #[test]
    fn update_requires_an_id() {
        assert!(Cli::try_parse_from(["linear", "issue", "update", "--priority", "1"]).is_err());
    }

    #[test]
    fn update_requires_a_change() {
        let update = |args: &[&str]| {
            let argv = ["linear", "issue", "update", "ENG-123"];
            Cli::try_parse_from(argv.into_iter().chain(args.iter().copied())).map(|_| ())
        };
        assert!(update(&[]).is_err());

        // Every option of the command is a change, so a new one must be in
        // the group too.
        let cli = Cli::command();
        let command = cli
            .find_subcommand("issue")
            .and_then(|issue| issue.find_subcommand("update"))
            .unwrap();
        for arg in command.get_opts() {
            let flag = format!("--{}", arg.get_long().unwrap());
            assert!(update(&[&flag, "1"]).is_ok(), "{flag}");
        }

        for flag in ["--assignee", "--estimate", "--due-date", "--parent"] {
            assert!(update(&[flag, "none"]).is_ok(), "{flag} none");
        }
        assert!(update(&["--title", "T", "--priority", "1", "--add-labels", "a"]).is_ok());
        assert!(update(&["--add-labels", "a", "--remove-labels", "b"]).is_ok());
        assert!(update(&["--labels", "a", "--add-labels", "b"]).is_err());
        assert!(update(&["--labels", "a", "--remove-labels", "b"]).is_err());
    }

    fn issue_refs(identifiers: &[&str]) -> Vec<IssueRef> {
        identifiers
            .iter()
            .map(|identifier| {
                serde_json::from_value(json!({
                    "id": format!("uuid-{identifier}"),
                    "identifier": identifier,
                    "team": { "id": "team-1", "name": "Engineering", "key": "ENG" },
                }))
                .unwrap()
            })
            .collect()
    }

    #[test]
    fn batch_failure_lists_updated_failed_and_unsent_issues() {
        let updated = issue_refs(&["ENG-1", "ENG-2"]);
        let failed = issue_refs(&["ENG-3", "ENG-4"]);
        let unsent = issue_refs(&["ENG-5"]);
        assert_eq!(
            batch_failure_message(&updated, &failed, &unsent, Outcome::Unknown),
            "updated: ENG-1, ENG-2; may have been updated: ENG-3, ENG-4; not sent: ENG-5"
        );
        assert_eq!(
            batch_failure_message(&updated, &failed, &unsent, Outcome::NotApplied),
            "updated: ENG-1, ENG-2; not updated: ENG-3, ENG-4; not sent: ENG-5"
        );
    }

    #[test]
    fn batch_failure_omits_empty_groups() {
        let failed = issue_refs(&["ENG-1"]);
        let other = issue_refs(&["ENG-2"]);
        assert_eq!(
            batch_failure_message(&[], &failed, &[], Outcome::Unknown),
            "may have been updated: ENG-1"
        );
        assert_eq!(
            batch_failure_message(&[], &failed, &other, Outcome::NotApplied),
            "not updated: ENG-1; not sent: ENG-2"
        );
        assert_eq!(
            batch_failure_message(&other, &failed, &[], Outcome::Unknown),
            "updated: ENG-2; may have been updated: ENG-1"
        );
    }

    fn graphql_error(errors: serde_json::Value) -> linear_api::Error {
        linear_api::Error::GraphQl(serde_json::from_value(errors).unwrap())
    }

    #[test]
    fn request_rejected_before_the_mutation_is_not_applied() {
        let error = graphql_error(json!([{ "message": "Authentication required" }]));
        assert_eq!(outcome(&error), Outcome::NotApplied);
    }

    #[test]
    fn graphql_error_from_the_mutation_leaves_the_outcome_open() {
        for errors in [
            json!([{ "message": "Boom", "path": ["issueBatchUpdate"] }]),
            json!([{ "message": "Boom", "path": ["issueBatchUpdate", "issues", 0, "state"] }]),
            json!([{ "message": "a" }, { "message": "b", "path": ["issueBatchUpdate"] }]),
            json!([]),
        ] {
            assert_eq!(
                outcome(&graphql_error(errors.clone())),
                Outcome::Unknown,
                "{errors}"
            );
        }
    }

    #[test]
    fn unusable_response_leaves_the_outcome_open() {
        let deserialize = serde_json::from_str::<IssueRef>("{}").unwrap_err();
        for error in [
            linear_api::Error::Deserialize(deserialize),
            linear_api::Error::NoData,
            linear_api::Error::MissingEntity {
                mutation: "issueBatchUpdate",
                entity: "issues",
            },
            linear_api::Error::MutationFailed("issueBatchUpdate"),
            linear_api::Error::UnexpectedResponse {
                status: 504,
                body: "<html>Gateway Timeout</html>".to_owned(),
            },
        ] {
            assert_eq!(outcome(&error), Outcome::Unknown, "{error}");
        }
    }

    /// Enough issues for three batches: 50, 50 and 20.
    const ISSUE_COUNT: usize = 120;

    fn identifiers(range: RangeInclusive<usize>) -> Vec<String> {
        range.map(|n| format!("ENG-{n}")).collect()
    }

    fn list(range: RangeInclusive<usize>) -> String {
        identifiers(range).join(", ")
    }

    fn client(base_url: &str) -> LinearClient {
        LinearClient::with_base_url(&Credential::ApiKey("key".to_owned()), base_url).unwrap()
    }

    async fn update_all(base_url: &str) -> Result<Vec<Issue>> {
        let identifiers = identifiers(1..=ISSUE_COUNT);
        let identifiers: Vec<&str> = identifiers.iter().map(String::as_str).collect();
        let input = IssueUpdateInput {
            priority: Some(2),
            ..IssueUpdateInput::default()
        };
        update_in_batches(&client(base_url), &issue_refs(&identifiers), &input).await
    }

    /// The response to a batch that updated the issues in `range`.
    fn updated(range: RangeInclusive<usize>) -> Reply {
        let issues: Vec<serde_json::Value> = identifiers(range)
            .iter()
            .map(|identifier| {
                json!({
                    "id": format!("uuid-{identifier}"),
                    "identifier": identifier,
                    "title": "Title",
                    "description": null,
                    "priority": 2,
                    "priorityLabel": "High",
                    "state": { "id": "s1", "name": "Todo", "type": "unstarted", "color": "gray" },
                    "assignee": null,
                    "team": { "id": "team-1", "name": "Engineering", "key": "ENG" },
                    "project": null,
                    "labels": { "nodes": [] },
                    "url": "https://linear.app/x/issue/ENG-1",
                    "dueDate": null,
                    "estimate": null,
                    "branchName": "branch",
                    "createdAt": "2026-01-01T00:00:00.000Z",
                    "updatedAt": "2026-01-01T00:00:00.000Z",
                })
            })
            .collect();
        let payload = json!({ "success": true, "issues": issues });
        Reply::ok(json!({ "data": { "issueBatchUpdate": payload } }).to_string())
    }

    /// The error from updating [`ISSUE_COUNT`] issues when the server gives
    /// `replies`, the last of which is a failure.
    async fn batch_error(replies: Vec<Reply>) -> anyhow::Error {
        let reply_count = replies.len();
        let server = MockServer::start(replies).await;
        let error = update_all(&server.url()).await.unwrap_err();
        assert_eq!(
            server.requests().len(),
            reply_count,
            "no batch may be sent after a failed one"
        );
        error
    }

    fn http_error(error: &anyhow::Error) -> bool {
        matches!(error.downcast_ref(), Some(linear_api::Error::Http(_)))
    }

    #[tokio::test]
    async fn batches_hold_at_most_50_issues() {
        let server =
            MockServer::start([updated(1..=50), updated(51..=100), updated(101..=120)]).await;
        let issues = update_all(&server.url()).await.unwrap();
        let updated: Vec<String> = issues.into_iter().map(|issue| issue.identifier).collect();
        assert_eq!(updated, identifiers(1..=ISSUE_COUNT));

        let sent: Vec<serde_json::Value> = server
            .requests()
            .iter()
            .map(|request| {
                let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
                body["variables"].clone()
            })
            .collect();
        let expected = [1..=50, 51..=100, 101..=120].map(|range| {
            let ids: Vec<String> = range.map(|n| format!("uuid-ENG-{n}")).collect();
            json!({ "ids": ids, "input": { "priority": 2 } })
        });
        assert_eq!(sent, expected);
    }

    #[tokio::test]
    async fn rejected_first_batch_is_not_updated() {
        let rejection = Reply::ok(r#"{"errors":[{"message":"Rate limited"}]}"#);
        let error = batch_error(vec![rejection]).await;
        assert_eq!(
            format!("{error:#}"),
            format!(
                "not updated: {}; not sent: {}: GraphQL error: Rate limited",
                list(1..=50),
                list(51..=120)
            )
        );
    }

    #[tokio::test]
    async fn rejected_later_batch_is_not_updated() {
        let rejection = Reply::ok(r#"{"errors":[{"message":"Rate limited"}]}"#);
        let error = batch_error(vec![updated(1..=50), rejection]).await;
        assert_eq!(
            format!("{error:#}"),
            format!(
                "updated: {}; not updated: {}; not sent: {}: GraphQL error: Rate limited",
                list(1..=50),
                list(51..=100),
                list(101..=120)
            )
        );
    }

    #[tokio::test]
    async fn batch_that_failed_while_running_may_have_been_updated() {
        let failure =
            Reply::ok(r#"{"data":null,"errors":[{"message":"Boom","path":["issueBatchUpdate"]}]}"#);
        let error = batch_error(vec![updated(1..=50), updated(51..=100), failure]).await;
        assert_eq!(
            format!("{error:#}"),
            format!(
                "updated: {}; may have been updated: {}: GraphQL error: Boom",
                list(1..=100),
                list(101..=120)
            )
        );
    }

    #[tokio::test]
    async fn batch_answered_by_a_gateway_may_have_been_updated() {
        let page = Reply::Response {
            status: 504,
            body: "<html>Gateway Timeout</html>".to_owned(),
        };
        let error = batch_error(vec![page]).await;
        assert_eq!(
            format!("{error:#}"),
            format!(
                "may have been updated: {}; not sent: {}: \
                 unexpected response (HTTP 504): <html>Gateway Timeout</html>",
                list(1..=50),
                list(51..=120)
            )
        );
    }

    /// The timeout runs on paused time, which the server starts once it has
    /// the request: time then skips ahead whenever the runtime is idle, so
    /// pausing it earlier could time out the connection attempt instead.
    #[tokio::test]
    async fn batch_without_a_usable_answer_may_have_been_updated() {
        let truncated = Reply::Truncated {
            body: "{".to_owned(),
        };
        let timeout = Reply::Hang {
            on_request: tokio::time::pause,
        };
        for failure in [Reply::Disconnect, truncated, timeout] {
            let error = batch_error(vec![updated(1..=50), failure.clone()]).await;
            assert!(http_error(&error), "{failure:?}: {error:#}");
            assert_eq!(
                error.to_string(),
                format!(
                    "updated: {}; may have been updated: {}; not sent: {}",
                    list(1..=50),
                    list(51..=100),
                    list(101..=120)
                ),
                "{failure:?}"
            );
        }
    }

    #[tokio::test]
    async fn batch_is_not_updated_without_a_connection() {
        let error = update_all(REFUSING_URL).await.unwrap_err();
        assert!(http_error(&error), "{error:#}");
        assert_eq!(
            error.to_string(),
            format!(
                "not updated: {}; not sent: {}",
                list(1..=50),
                list(51..=120)
            )
        );
    }

    fn resolved(issues: &[(&str, &str)]) -> Reply {
        let data: serde_json::Map<String, serde_json::Value> = issues
            .iter()
            .enumerate()
            .map(|(i, (identifier, team))| {
                let issue = json!({
                    "id": format!("uuid-{identifier}"),
                    "identifier": identifier,
                    "team": { "id": team, "name": team, "key": team },
                });
                (format!("i{i}"), issue)
            })
            .collect();
        Reply::ok(json!({ "data": data }).to_string())
    }

    #[tokio::test]
    async fn update_sends_repeated_issues_once() {
        let server = MockServer::start([
            resolved(&[("ENG-1", "ENG"), ("ENG-2", "ENG"), ("ENG-1", "ENG")]),
            Reply::Disconnect,
        ])
        .await;
        let targets = Targets::Batch(ids(&["ENG-1", "ENG-2", "uuid-ENG-1"]));
        let error = update(&client(&server.url()), targets, IssueUpdateInput::default())
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "may have been updated: ENG-1, ENG-2");

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        let body: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
        assert_eq!(
            body["variables"]["ids"],
            json!(["uuid-ENG-1", "uuid-ENG-2"])
        );
    }

    #[tokio::test]
    async fn update_with_a_missing_issue_updates_nothing() {
        let server = MockServer::start([Reply::ok(
            r#"{"errors":[{"message":"Entity not found: Issue","path":["i1"]}]}"#,
        )])
        .await;
        let targets = Targets::Batch(ids(&["ENG-1", "ENG-999"]));
        let error = update(&client(&server.url()), targets, IssueUpdateInput::default())
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "GraphQL error: ENG-999: Entity not found: Issue"
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn update_rejects_a_state_for_several_teams() {
        let server = MockServer::start([resolved(&[("ENG-1", "ENG"), ("OPS-1", "OPS")])]).await;
        let input = IssueUpdateInput {
            state_id: Some("state-1".to_owned()),
            ..IssueUpdateInput::default()
        };
        let targets = Targets::Batch(ids(&["ENG-1", "OPS-1"]));
        let error = update(&client(&server.url()), targets, input)
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "--state takes a state from one team, but the issues are in ENG, OPS"
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn update_parent_accepts_identifier() {
        assert_eq!(
            parse_update_parent(&["--parent", "ENG-100"]),
            Some(Patch::Set("ENG-100".to_owned()))
        );
    }

    #[test]
    fn update_parent_none_clears_parent() {
        assert_eq!(
            parse_update_parent(&["--parent", "none"]),
            Some(Patch::Clear)
        );
    }

    #[test]
    fn update_without_parent_leaves_it_unchanged() {
        assert_eq!(parse_update_parent(&["--title", "T"]), None);
    }

    #[test]
    fn list_without_flags_has_no_filter() {
        assert_eq!(list_filter(None, None, None, None, None), None);
    }

    #[test]
    fn list_team_matches_key_ignoring_case() {
        assert_eq!(
            list_filter(Some("eng"), None, None, None, None),
            Some(json!({ "team": { "key": { "eqIgnoreCase": "eng" } } }))
        );
    }

    #[test]
    fn list_assignee_me_matches_the_viewer() {
        assert_eq!(
            list_filter(None, Some("me"), None, None, None),
            Some(json!({ "assignee": { "isMe": { "eq": true } } }))
        );
    }

    #[test]
    fn list_assignee_me_is_case_sensitive() {
        assert_eq!(
            list_filter(None, Some("Me"), None, None, None),
            Some(json!({ "assignee": { "displayName": { "containsIgnoreCase": "Me" } } }))
        );
    }

    #[test]
    fn list_assignee_matches_part_of_display_name() {
        assert_eq!(
            list_filter(None, Some("ada"), None, None, None),
            Some(json!({ "assignee": { "displayName": { "containsIgnoreCase": "ada" } } }))
        );
    }

    #[test]
    fn list_state_matches_name_ignoring_case() {
        assert_eq!(
            list_filter(None, None, Some("in progress"), None, None),
            Some(json!({ "state": { "name": { "eqIgnoreCase": "in progress" } } }))
        );
    }

    #[test]
    fn list_label_matches_any_label_by_name() {
        assert_eq!(
            list_filter(None, None, None, Some("bug"), None),
            Some(json!({ "labels": { "some": { "name": { "eqIgnoreCase": "bug" } } } }))
        );
    }

    #[test]
    fn list_project_matches_part_of_name() {
        assert_eq!(
            list_filter(None, None, None, None, Some("roadmap")),
            Some(json!({ "project": { "name": { "containsIgnoreCase": "roadmap" } } }))
        );
    }

    #[test]
    fn list_flags_combine() {
        assert_eq!(
            list_filter(
                Some("ENG"),
                Some("me"),
                Some("Todo"),
                Some("bug"),
                Some("Q3"),
            ),
            Some(json!({
                "team": { "key": { "eqIgnoreCase": "ENG" } },
                "assignee": { "isMe": { "eq": true } },
                "state": { "name": { "eqIgnoreCase": "Todo" } },
                "labels": { "some": { "name": { "eqIgnoreCase": "bug" } } },
                "project": { "name": { "containsIgnoreCase": "Q3" } },
            }))
        );
    }

    fn issue_json() -> serde_json::Value {
        json!({
            "identifier": "ENG-1",
            "dueDate": "2026-01-31",
            "due_date": "snake",
            "createdAt": "2026-01-01T00:00:00.000Z",
            "estimate": null,
        })
    }

    #[test]
    fn lookup_field_prefers_the_exact_key() {
        let issue = issue_json();
        assert_eq!(lookup_field(&issue, "identifier"), Some(&json!("ENG-1")));
        assert_eq!(lookup_field(&issue, "dueDate"), Some(&json!("2026-01-31")));
        assert_eq!(lookup_field(&issue, "due_date"), Some(&json!("snake")));
    }

    #[test]
    fn lookup_field_falls_back_to_camel_case() {
        let issue = issue_json();
        assert_eq!(
            lookup_field(&issue, "created_at"),
            Some(&json!("2026-01-01T00:00:00.000Z"))
        );
    }

    #[test]
    fn lookup_field_finds_null_values() {
        assert_eq!(lookup_field(&issue_json(), "estimate"), Some(&json!(null)));
    }

    #[test]
    fn lookup_field_misses_unknown_fields() {
        let issue = issue_json();
        assert_eq!(lookup_field(&issue, "assignee"), None);
        assert_eq!(lookup_field(&issue, "Identifier"), None);
    }

    fn lines(fields: &[&str]) -> Result<String> {
        let fields: Vec<_> = fields.iter().map(ToString::to_string).collect();
        field_lines(&issue_json(), &fields)
    }

    #[test]
    fn null_fields_are_empty_lines() {
        assert_eq!(lines(&["estimate", "identifier"]).unwrap(), "\nENG-1");
        assert_eq!(lines(&["identifier", "estimate"]).unwrap(), "ENG-1\n");
        assert_eq!(lines(&["estimate"]).unwrap(), "");
    }

    #[test]
    fn unknown_field_is_an_error_after_known_ones() {
        let error = lines(&["identifier", "nope"]).unwrap_err();
        assert_eq!(error.to_string(), "unknown field: nope");
    }

    #[test]
    fn camel_case_converts_snake_case() {
        assert_eq!(to_camel_case("due_date"), "dueDate");
        assert_eq!(to_camel_case("branch_name_for_git"), "branchNameForGit");
    }

    #[test]
    fn camel_case_keeps_camel_case_and_single_words() {
        assert_eq!(to_camel_case("dueDate"), "dueDate");
        assert_eq!(to_camel_case("title"), "title");
        assert_eq!(to_camel_case(""), "");
    }

    #[test]
    fn camel_case_edge_cases() {
        assert_eq!(to_camel_case("_due_date"), "DueDate");
        assert_eq!(to_camel_case("due_date_"), "dueDate");
        assert_eq!(to_camel_case("due__date"), "dueDate");
        assert_eq!(to_camel_case("Due_Date"), "DueDate");
        assert_eq!(to_camel_case("due_2"), "due2");
    }
}
