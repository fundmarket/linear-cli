use crate::pagination::Connection;
use crate::types::team::Team;
use serde::Deserialize;

pub const TEAM_QUERY: &str = concat!(
    "query Team($id: String!) { team(id: $id) { ",
    team_fields!(),
    " } }",
);

pub const TEAMS_QUERY: &str = concat!(
    "query Teams($first: Int, $after: String, $last: Int, $before: String) {",
    " teams(first: $first, after: $after, last: $last, before: $before) { nodes { ",
    team_fields!(),
    " } ",
    page_info!(),
    " } }",
);

#[derive(Debug, Deserialize)]
pub struct TeamResponse {
    pub team: Team,
}

#[derive(Debug, Deserialize)]
pub struct TeamsResponse {
    pub teams: Connection<Team>,
}
