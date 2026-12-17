use crate::commands::relation::RelationCommand;
use crate::output::print_json;
use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use clap::Subcommand;
use linear_api::Issue;
use linear_api::IssueCreateInput;
use linear_api::IssueRef;
use linear_api::IssueRelationCreateInput;
use linear_api::IssueRelationType;
use linear_api::IssueUpdateInput;
use linear_api::LinearClient;
use linear_api::Patch;
use linear_api::queries::issue::ISSUE_BATCH_UPDATE_LIMIT;
use linear_api::types::issue::TeamSummary;
use std::collections::HashMap;
use std::collections::HashSet;

#[derive(Debug, Subcommand)]
pub enum IssueCommand {
    /// List issues
    List {
        /// Filter by team key (e.g. ENG)
        #[arg(long)]
        team: Option<String>,
        /// Filter by assignee (user display name, or "me")
        #[arg(long)]
        assignee: Option<String>,
        /// Filter by workflow state name
        #[arg(long)]
        state: Option<String>,
        /// Filter by label name
        #[arg(long)]
        label: Option<String>,
        /// Filter by project name
        #[arg(long)]
        project: Option<String>,
        /// Maximum number of results
        #[arg(long, default_value = "50")]
        limit: i32,
    },
    /// Show issue details
    Show {
        /// Issue ID or identifier (e.g. ENG-123)
        id: String,
        /// Show only specific field(s)
        #[arg(long)]
        field: Vec<String>,
    },
    /// Create a new issue
    Create {
        /// Issue title
        #[arg(long)]
        title: String,
        /// Team key (e.g. ENG)
        #[arg(long)]
        team: String,
        /// Description (markdown)
        #[arg(long)]
        description: Option<String>,
        /// Assignee user ID
        #[arg(long)]
        assignee: Option<String>,
        /// Workflow state ID
        #[arg(long)]
        state: Option<String>,
        /// Priority (0=none, 1=urgent, 2=high, 3=medium, 4=low)
        #[arg(long)]
        priority: Option<i32>,
        /// Label IDs (comma-separated)
        #[arg(long, value_delimiter = ',')]
        labels: Vec<String>,
        /// Project ID
        #[arg(long)]
        project: Option<String>,
        /// Estimate (story points)
        #[arg(long)]
        estimate: Option<i32>,
        /// Due date (YYYY-MM-DD)
        #[arg(long)]
        due_date: Option<String>,
        /// Parent issue ID or identifier
        #[arg(long)]
        parent: Option<String>,
        /// Issue IDs or identifiers that block the new issue (comma-separated)
        #[arg(long, value_delimiter = ',')]
        blocked_by: Vec<String>,
    },
    /// Update one or more existing issues
    ///
    /// With more than one ID, or with "-", every issue gets the same update
    /// and the output is a JSON array.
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
        /// New assignee user ID
        #[arg(long)]
        assignee: Option<String>,
        /// New workflow state ID
        #[arg(long)]
        state: Option<String>,
        /// New priority (0=none, 1=urgent, 2=high, 3=medium, 4=low)
        #[arg(long)]
        priority: Option<i32>,
        /// New estimate (story points)
        #[arg(long)]
        estimate: Option<i32>,
        /// New due date (YYYY-MM-DD)
        #[arg(long)]
        due_date: Option<String>,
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
        #[arg(long, value_name = "ID", value_parser = parse_parent)]
        parent: Option<Patch<String>>,
    },
    /// Mark one or more issues as completed
    ///
    /// With more than one ID, or with "-", the output is a JSON array.
    Close {
        /// Issue IDs or identifiers (e.g. ENG-123); "-" reads whitespace-separated IDs from stdin
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
    },
    /// Search issues by text
    Search {
        /// Search query
        query: String,
        /// Maximum number of results
        #[arg(long, default_value = "20")]
        limit: i32,
    },
    /// Manage issue relations (blocks, blocked by, related, duplicates)
    Relation {
        #[command(subcommand)]
        command: RelationCommand,
    },
}

pub async fn run(command: &IssueCommand, client: &LinearClient) -> Result<()> {
    match command {
        IssueCommand::List {
            team,
            assignee,
            state,
            label,
            project,
            limit,
        } => list(client, team, assignee, state, label, project, *limit).await,
        IssueCommand::Show { id, field } => show(client, id, field).await,
        IssueCommand::Create {
            title,
            team,
            description,
            assignee,
            state,
            priority,
            labels,
            project,
            estimate,
            due_date,
            parent,
            blocked_by,
        } => {
            create(
                client,
                title,
                team,
                description.as_deref(),
                assignee.as_deref(),
                state.as_deref(),
                *priority,
                labels,
                project.as_deref(),
                *estimate,
                due_date.as_deref(),
                parent.as_deref(),
                blocked_by,
            )
            .await
        }
        IssueCommand::Update {
            ids,
            title,
            description,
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
            let input = IssueUpdateInput {
                title: title.clone(),
                description: description.clone(),
                assignee_id: assignee.clone(),
                state_id: state.clone(),
                priority: *priority,
                estimate: *estimate,
                due_date: due_date.clone(),
                label_ids: non_empty(labels),
                added_label_ids: non_empty(add_labels),
                removed_label_ids: non_empty(remove_labels),
                parent_id: parent.clone().unwrap_or_default(),
                ..IssueUpdateInput::default()
            };
            update(client, targets(ids, read_stdin)?, input).await
        }
        IssueCommand::Close { ids } => close(client, targets(ids, read_stdin)?).await,
        IssueCommand::Search { query, limit } => search(client, query, *limit).await,
        IssueCommand::Relation { command } => crate::commands::relation::run(command, client).await,
    }
}

#[allow(clippy::too_many_arguments)]
async fn list(
    client: &LinearClient,
    team: &Option<String>,
    assignee: &Option<String>,
    state: &Option<String>,
    label: &Option<String>,
    project: &Option<String>,
    limit: i32,
) -> Result<()> {
    let mut filter = serde_json::Map::new();

    if let Some(team) = team {
        filter.insert("team".into(), serde_json::json!({ "key": { "eq": team } }));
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

    let filter_value = if filter.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(filter))
    };

    let connection = client.issues(filter_value, Some(limit), None).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

async fn show(client: &LinearClient, id: &str, fields: &[String]) -> Result<()> {
    if !fields.is_empty() {
        let issue: serde_json::Value = client
            .execute(
                linear_api::queries::issue::ISSUE_QUERY,
                linear_api::queries::issue::IdVariable { id: id.to_owned() },
            )
            .await
            .context("failed to fetch issue")?;

        let issue_obj = issue.get("issue").context("missing issue in response")?;

        for field in fields {
            let value = issue_obj.get(field).or_else(|| {
                let camel = to_camel_case(field);
                issue_obj.get(&camel)
            });

            match value {
                Some(serde_json::Value::String(s)) => println!("{s}"),
                Some(serde_json::Value::Null) => {}
                Some(v) => println!("{v}"),
                None => anyhow::bail!("unknown field: {field}"),
            }
        }
        return Ok(());
    }

    let issue = client.issue(id).await?;
    print_json(&issue)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn create(
    client: &LinearClient,
    title: &str,
    team: &str,
    description: Option<&str>,
    assignee: Option<&str>,
    state: Option<&str>,
    priority: Option<i32>,
    labels: &[String],
    project: Option<&str>,
    estimate: Option<i32>,
    due_date: Option<&str>,
    parent: Option<&str>,
    blocked_by: &[String],
) -> Result<()> {
    let teams_response: serde_json::Value = client
        .execute(
            "query Teams { teams { nodes { id key } } }",
            serde_json::Value::Null,
        )
        .await
        .context("failed to fetch teams")?;

    let team_id = teams_response["teams"]["nodes"]
        .as_array()
        .context("invalid teams response")?
        .iter()
        .find(|t| t["key"].as_str() == Some(team))
        .context(format!("team with key '{team}' not found"))?["id"]
        .as_str()
        .context("invalid team ID")?
        .to_owned();

    let input = IssueCreateInput {
        team_id,
        title: Some(title.to_owned()),
        description: description.map(String::from),
        assignee_id: assignee.map(String::from),
        state_id: state.map(String::from),
        priority,
        label_ids: if labels.is_empty() {
            None
        } else {
            Some(labels.to_vec())
        },
        project_id: project.map(String::from),
        estimate,
        due_date: due_date.map(String::from),
        parent_id: parent.map(String::from),
        ..IssueCreateInput::default()
    };

    let issue = client.create_issue(input).await?;

    for blocker in blocked_by {
        client
            .create_issue_relation(IssueRelationCreateInput {
                issue_id: blocker.clone(),
                related_issue_id: issue.id.clone(),
                relation_type: IssueRelationType::Blocks,
            })
            .await
            .with_context(|| {
                format!(
                    "created {} but failed to mark it as blocked by {blocker}",
                    issue.identifier
                )
            })?;
    }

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

    if input.title.is_some() || input.description.is_some() {
        bail!("--title and --description can only be used with a single issue");
    }

    let issues = resolve_unique(client, &ids).await?;
    if input.state_id.is_some() {
        let teams = teams_of(&issues);
        if teams.len() > 1 {
            let keys: Vec<&str> = teams.iter().map(|(team, _)| team.key.as_str()).collect();
            bail!(
                "--state takes a state from one team, but the issues are in {}",
                keys.join(", ")
            );
        }
    }

    let updated = update_in_batches(client, vec![(issues, input)]).await?;
    print_json(&updated)
}

async fn close(client: &LinearClient, targets: Targets) -> Result<()> {
    let (ids, single) = match targets {
        Targets::Single(id) => (vec![id], true),
        Targets::Batch(ids) => (ids, false),
    };

    let issues = resolve_unique(client, &ids).await?;
    let teams = teams_of(&issues);
    let completed = completed_states(client, &teams).await?;

    let batches = teams
        .into_iter()
        .map(|(team, issues)| {
            let input = IssueUpdateInput {
                state_id: Some(completed[&team.id].clone()),
                ..IssueUpdateInput::default()
            };
            (issues, input)
        })
        .collect();
    let mut updated = update_in_batches(client, batches).await?;

    let order: HashMap<&str, usize> = issues
        .iter()
        .enumerate()
        .map(|(i, issue)| (issue.id.as_str(), i))
        .collect();
    updated.sort_by_key(|issue| order.get(issue.id.as_str()).copied());

    if single {
        print_json(
            updated
                .first()
                .context("Linear returned no updated issue")?,
        )
    } else {
        print_json(&updated)
    }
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

/// Groups issues by team, in order of first appearance.
fn teams_of(issues: &[IssueRef]) -> Vec<(TeamSummary, Vec<IssueRef>)> {
    let mut teams: Vec<(TeamSummary, Vec<IssueRef>)> = Vec::new();
    for issue in issues {
        match teams.iter_mut().find(|(team, _)| team.id == issue.team.id) {
            Some((_, members)) => members.push(issue.clone()),
            None => teams.push((issue.team.clone(), vec![issue.clone()])),
        }
    }
    teams
}

/// Maps each team's ID to its first completed state, by board position.
async fn completed_states(
    client: &LinearClient,
    teams: &[(TeamSummary, Vec<IssueRef>)],
) -> Result<HashMap<String, String>> {
    let team_ids: Vec<&str> = teams.iter().map(|(team, _)| team.id.as_str()).collect();
    let filter = serde_json::json!({
        "team": { "id": { "in": team_ids } },
        "type": { "eq": "completed" },
    });
    let states = client.workflow_states(Some(filter), Some(250)).await?;

    let mut completed: HashMap<String, (f64, String)> = HashMap::new();
    for state in states.nodes {
        let entry = completed
            .entry(state.team.id)
            .or_insert((state.position, state.id.clone()));
        if state.position < entry.0 {
            *entry = (state.position, state.id);
        }
    }

    for (team, _) in teams {
        if !completed.contains_key(&team.id) {
            bail!("no completed state found for team {}", team.key);
        }
    }
    Ok(completed
        .into_iter()
        .map(|(team, (_, state))| (team, state))
        .collect())
}

/// Applies each update to its issues, at most [`ISSUE_BATCH_UPDATE_LIMIT`]
/// per request.
///
/// Requests are separate, so a failure leaves earlier issues updated; the
/// error lists which were and which weren't.
async fn update_in_batches(
    client: &LinearClient,
    batches: Vec<(Vec<IssueRef>, IssueUpdateInput)>,
) -> Result<Vec<Issue>> {
    let all: Vec<&str> = batches
        .iter()
        .flat_map(|(issues, _)| issues.iter().map(|issue| issue.identifier.as_str()))
        .collect();

    let mut updated = Vec::new();
    let mut sent = 0;
    for (issues, input) in &batches {
        for chunk in issues.chunks(ISSUE_BATCH_UPDATE_LIMIT) {
            let ids: Vec<String> = chunk.iter().map(|issue| issue.id.clone()).collect();
            match client.batch_update_issues(&ids, input).await {
                Ok(issues) => {
                    updated.extend(issues);
                    sent += chunk.len();
                }
                Err(error) if sent == 0 => return Err(error.into()),
                Err(error) => {
                    let (done, rest) = all.split_at(sent);
                    return Err(anyhow::Error::new(error).context(format!(
                        "updated {} but not {}",
                        done.join(", "),
                        rest.join(", ")
                    )));
                }
            }
        }
    }
    Ok(updated)
}

async fn search(client: &LinearClient, query: &str, limit: i32) -> Result<()> {
    let connection = client.search_issues(query, Some(limit)).await?;
    print_json(&connection.nodes)?;
    Ok(())
}

fn parse_parent(value: &str) -> Result<Patch<String>, std::convert::Infallible> {
    Ok(if value == "none" {
        Patch::Clear
    } else {
        Patch::Set(value.to_owned())
    })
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
    use clap::Parser;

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
    fn update_requires_an_id() {
        assert!(Cli::try_parse_from(["linear", "issue", "update", "--priority", "1"]).is_err());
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
        assert_eq!(parse_update_parent(&[]), None);
    }
}
