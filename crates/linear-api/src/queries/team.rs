use crate::pagination::Connection;
use crate::types::team::Team;
use serde::Deserialize;

pub const TEAM_QUERY: &str = r#"
    query Team($id: String!) {
        team(id: $id) {
            id name key description color icon private
            cyclesEnabled issueEstimationType createdAt updatedAt
        }
    }
"#;

pub const TEAMS_QUERY: &str = r#"
    query Teams($first: Int, $after: String) {
        teams(first: $first, after: $after) {
            nodes {
                id name key description color icon private
                cyclesEnabled issueEstimationType createdAt updatedAt
            }
            pageInfo { hasNextPage endCursor }
        }
    }
"#;

#[derive(Debug, Deserialize)]
pub struct TeamResponse {
    pub team: Team,
}

#[derive(Debug, Deserialize)]
pub struct TeamsResponse {
    pub teams: Connection<Team>,
}
