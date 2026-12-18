use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::project::Project;
use serde::Deserialize;
use serde::Serialize;

pub const PROJECT_QUERY: &str = r#"
    query Project($id: String!) {
        project(id: $id) {
            id name description icon color state
            priority priorityLabel progress
            lead { id name displayName }
            startDate targetDate url createdAt updatedAt
        }
    }
"#;

pub const PROJECTS_QUERY: &str = r#"
    query Projects($filter: ProjectFilter, $first: Int, $after: String) {
        projects(filter: $filter, first: $first, after: $after) {
            nodes {
                id name description icon color state
                priority priorityLabel progress
                lead { id name displayName }
                startDate targetDate url createdAt updatedAt
            }
            pageInfo { hasNextPage endCursor }
        }
    }
"#;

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
