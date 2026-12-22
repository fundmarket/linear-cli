//! Checks the operations in this module against the schema in `schema/`.

use super::comment;
use super::cycle;
use super::issue;
use super::label;
use super::project;
use super::relation;
use super::team;
use super::template;
use super::user;
use super::viewer;
use super::workflow_state;
use apollo_compiler::ExecutableDocument;
use apollo_compiler::Schema;
use apollo_compiler::ast;
use apollo_compiler::validation::Valid;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Pairs each operation constant with its own name.
macro_rules! named {
    ($($module:ident::$name:ident),* $(,)?) => {
        vec![$((stringify!($name), $module::$name.to_owned())),*]
    };
}

/// Every operation, with the name of the constant or function it comes from.
fn operations() -> Vec<(&'static str, String)> {
    let mut operations = named![
        comment::COMMENT_CREATE_MUTATION,
        comment::ISSUE_COMMENTS_QUERY,
        cycle::CYCLES_QUERY,
        cycle::CYCLE_QUERY,
        issue::ISSUES_QUERY,
        issue::ISSUE_BATCH_UPDATE_MUTATION,
        issue::ISSUE_CREATE_MUTATION,
        issue::ISSUE_QUERY,
        issue::ISSUE_UPDATE_MUTATION,
        issue::SEARCH_ISSUES_QUERY,
        label::LABELS_QUERY,
        project::PROJECTS_QUERY,
        project::PROJECT_QUERY,
        relation::ISSUE_RELATIONS_QUERY,
        relation::ISSUE_RELATION_CREATE_MUTATION,
        relation::ISSUE_RELATION_DELETE_MUTATION,
        relation::ISSUE_RELATION_UPDATE_MUTATION,
        team::TEAMS_QUERY,
        team::TEAM_QUERY,
        template::TEAM_TEMPLATES_QUERY,
        template::TEMPLATES_QUERY,
        template::TEMPLATE_CREATE_MUTATION,
        template::TEMPLATE_DELETE_MUTATION,
        template::TEMPLATE_QUERY,
        template::TEMPLATE_UPDATE_MUTATION,
        user::USERS_QUERY,
        viewer::VIEWER_QUERY,
        workflow_state::WORKFLOW_STATES_QUERY,
    ];
    for count in [1, 2, issue::ISSUE_BATCH_UPDATE_LIMIT] {
        operations.push(("resolve_issues_query", issue::resolve_issues_query(count)));
    }
    operations
}

/// The name and contents of each file in `dir`, a path relative to this crate,
/// that has the given extension.
fn read_files(dir: &str, extension: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .map(|path| {
            let contents =
                fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, contents)
        })
        .collect();
    assert!(
        !files.is_empty(),
        "no .{extension} files in {}",
        dir.display()
    );
    files.sort();
    files
}

fn schema_files() -> Vec<(String, String)> {
    read_files("../../schema", "graphql")
}

fn schema() -> Valid<Schema> {
    schema_files()
        .into_iter()
        .fold(Schema::builder(), |builder, (name, contents)| {
            builder.parse(contents, name)
        })
        .build()
        .and_then(Schema::validate)
        .unwrap_or_else(|e| panic!("the files in schema/ do not form a valid schema:\n{e}"))
}

/// The name of the operation that a line of source declares, if any: a string
/// constant, or a function named `*_query` or `*_mutation`.
fn declared_operation(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let item = line
        .strip_prefix("pub ")
        .or_else(|| line.strip_prefix("pub(crate) "))?;
    if let Some(constant) = item.strip_prefix("const ") {
        let (name, ty) = constant.split_once(':')?;
        return ty.trim_start().starts_with('&').then_some(name);
    }
    let (name, _) = item.strip_prefix("fn ")?.split_once('(')?;
    (name.ends_with("_query") || name.ends_with("_mutation")).then_some(name)
}

#[test]
fn each_schema_file_parses_on_its_own() {
    let failures: Vec<_> = schema_files()
        .into_iter()
        .filter_map(|(name, contents)| {
            let error = ast::Document::parse(contents, &name).err()?;
            Some(format!("schema/{name}:\n{}", error.errors))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn operations_are_valid_against_the_schema() {
    let schema = schema();
    let failures: Vec<_> = operations()
        .into_iter()
        .filter_map(|(name, operation)| {
            let error = ExecutableDocument::parse_and_validate(&schema, operation, name).err()?;
            Some(format!("{name}:\n{}", error.errors))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn operations_lists_every_declared_operation() {
    let sources = read_files("src/queries", "rs");
    let declared: BTreeSet<_> = sources
        .iter()
        .flat_map(|(_, source)| source.lines())
        .filter_map(declared_operation)
        .collect();
    let operations = operations();
    let listed: BTreeSet<_> = operations.iter().map(|(name, _)| *name).collect();
    let unlisted: Vec<_> = declared.difference(&listed).collect();
    assert!(
        unlisted.is_empty(),
        "add these to operations() so that they are validated: {unlisted:?}"
    );
    // A listed operation that is not found means that `declared_operation`
    // does not recognize how it is declared, and could miss others like it.
    let unrecognized: Vec<_> = listed.difference(&declared).collect();
    assert!(
        unrecognized.is_empty(),
        "declared_operation() does not recognize: {unrecognized:?}"
    );
}
