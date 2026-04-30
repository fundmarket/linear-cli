use crate::pagination::Connection;
use crate::types::cycle::Cycle;
use serde::Deserialize;
use serde::Serialize;

pub const CYCLE_QUERY: &str = r#"
    query Cycle($id: String!) {
        cycle(id: $id) {
            id name number startsAt endsAt isActive isNext isPast
            progress team { id name key } completedAt
        }
    }
"#;

pub const CYCLES_QUERY: &str = r#"
    query Cycles($filter: CycleFilter, $first: Int) {
        cycles(filter: $filter, first: $first) {
            nodes {
                id name number startsAt endsAt isActive isNext isPast
                progress team { id name key } completedAt
            }
            pageInfo { hasNextPage endCursor }
        }
    }
"#;

#[derive(Debug, Deserialize)]
pub struct CycleResponse {
    pub cycle: Cycle,
}

#[derive(Debug, Deserialize)]
pub struct CyclesResponse {
    pub cycles: Connection<Cycle>,
}

#[derive(Debug, Serialize)]
pub struct CyclesVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
}
