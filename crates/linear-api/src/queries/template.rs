use crate::pagination::Connection;
use crate::types::template::IssueTemplate;
use crate::types::template::TemplateCreateInput;
use crate::types::template::TemplateUpdateInput;
use serde::Deserialize;
use serde::Serialize;

macro_rules! template_query {
    ($head:literal, $tail:literal) => {
        concat!(
            $head,
            " id type name description templateData",
            " team { id name key }",
            " creator { id name displayName }",
            " createdAt updatedAt",
            $tail,
        )
    };
}

pub const TEMPLATE_QUERY: &str =
    template_query!("query Template($id: String!) { template(id: $id) {", "} }");

pub const TEMPLATES_QUERY: &str = template_query!(
    "query Templates($first: Int, $after: String) { templates(first: $first, after: $after) { nodes {",
    "} pageInfo { hasNextPage endCursor } } }"
);

pub const TEAM_TEMPLATES_QUERY: &str = template_query!(
    "query TeamTemplates($id: String!) { team(id: $id) { templates { nodes {",
    "} pageInfo { hasNextPage endCursor } } } }"
);

pub const TEMPLATE_CREATE_MUTATION: &str = template_query!(
    "mutation TemplateCreate($input: TemplateCreateInput!) { templateCreate(input: $input) { success template {",
    "} } }"
);

pub const TEMPLATE_UPDATE_MUTATION: &str = template_query!(
    "mutation TemplateUpdate($id: String!, $input: TemplateUpdateInput!) { templateUpdate(id: $id, input: $input) { success template {",
    "} } }"
);

pub const TEMPLATE_DELETE_MUTATION: &str = r#"
    mutation TemplateDelete($id: String!) {
        templateDelete(id: $id) {
            success
        }
    }
"#;

// ── Response types ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct TemplateResponse {
    pub template: IssueTemplate,
}

#[derive(Debug, Deserialize)]
pub struct TemplatesResponse {
    pub templates: Connection<IssueTemplate>,
}

#[derive(Debug, Deserialize)]
pub struct TeamTemplatesResponse {
    pub team: TeamWithTemplates,
}

#[derive(Debug, Deserialize)]
pub struct TeamWithTemplates {
    pub templates: Connection<IssueTemplate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateCreateResponse {
    pub template_create: TemplatePayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateUpdateResponse {
    pub template_update: TemplatePayload,
}

#[derive(Debug, Deserialize)]
pub struct TemplatePayload {
    pub success: bool,
    pub template: IssueTemplate,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDeleteResponse {
    pub template_delete: DeletePayload,
}

#[derive(Debug, Deserialize)]
pub struct DeletePayload {
    pub success: bool,
}

// ── Variable types ──────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct TemplatesVariables {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TemplateCreateVariables {
    pub input: TemplateCreateInput,
}

#[derive(Debug, Serialize)]
pub struct TemplateUpdateVariables {
    pub id: String,
    pub input: TemplateUpdateInput,
}
