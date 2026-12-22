use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::project::Project;
use serde::Deserialize;
use serde::Serialize;

pub const PROJECT_QUERY: &str = concat!(
    "query Project($id: String!) { project(id: $id) { ",
    project_fields!(),
    " } }",
);

pub const PROJECTS_QUERY: &str = concat!(
    "query Projects($filter: ProjectFilter, $first: Int, $after: String, $last: Int, $before: String) {",
    " projects(filter: $filter, first: $first, after: $after, last: $last, before: $before) { nodes { ",
    project_fields!(),
    " } ",
    page_info!(),
    " } }",
);

#[derive(Debug, Deserialize)]
pub struct ProjectResponse {
    pub project: Project,
}

#[derive(Debug, Deserialize)]
pub struct ProjectsResponse {
    pub projects: Connection<Project>,
}

#[derive(Debug, Serialize)]
pub struct ProjectsVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(flatten)]
    pub page: PageArgs,
}
