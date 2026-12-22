use crate::pagination::Connection;
pub use crate::queries::common::DeletePayload;
use crate::types::template::IssueTemplate;
use crate::types::template::TemplateCreateInput;
use crate::types::template::TemplateUpdateInput;
use serde::Deserialize;
use serde::Serialize;

pub const TEMPLATE_QUERY: &str = concat!(
    "query Template($id: String!) { template(id: $id) { ",
    template_fields!(),
    " } }",
);

// `Query.templates` is a plain `[Template!]!` list — no pagination args.
pub const TEMPLATES_QUERY: &str =
    concat!("query Templates { templates { ", template_fields!(), " } }");

pub const TEAM_TEMPLATES_QUERY: &str = concat!(
    "query TeamTemplates($id: String!, $first: Int, $after: String, $last: Int, $before: String) {",
    " team(id: $id) { templates(first: $first, after: $after, last: $last, before: $before) { nodes { ",
    template_fields!(),
    " } ",
    page_info!(),
    " } } }",
);

pub const TEMPLATE_CREATE_MUTATION: &str = concat!(
    "mutation TemplateCreate($input: TemplateCreateInput!) {",
    " templateCreate(input: $input) { success template { ",
    template_fields!(),
    " } } }",
);

pub const TEMPLATE_UPDATE_MUTATION: &str = concat!(
    "mutation TemplateUpdate($id: String!, $input: TemplateUpdateInput!) {",
    " templateUpdate(id: $id, input: $input) { success template { ",
    template_fields!(),
    " } } }",
);

pub const TEMPLATE_DELETE_MUTATION: &str = concat!(
    "mutation TemplateDelete($id: String!) { templateDelete(id: $id) { ",
    delete_payload_fields!(),
    " } }",
);

// ── Response types ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct TemplateResponse {
    pub template: IssueTemplate,
}

#[derive(Debug, Deserialize)]
pub struct TemplatesResponse {
    pub templates: Vec<IssueTemplate>,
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

// ── Variable types ──────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct TemplateCreateVariables {
    pub input: TemplateCreateInput,
}

#[derive(Debug, Serialize)]
pub struct TemplateUpdateVariables {
    pub id: String,
    pub input: TemplateUpdateInput,
}
