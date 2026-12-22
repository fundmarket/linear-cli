use crate::credential::Credential;
use crate::error::Error;
use crate::error::GraphQlError;
use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::queries::comment::COMMENT_CREATE_MUTATION;
use crate::queries::comment::CommentCreateInput;
use crate::queries::comment::CommentCreateResponse;
use crate::queries::comment::CommentCreateVariables;
use crate::queries::comment::ISSUE_COMMENTS_QUERY;
use crate::queries::comment::IssueCommentsResponse;
use crate::queries::comment::IssueCommentsVariables;
use crate::queries::common::DeletePayload;
use crate::queries::common::IdVariable;
use crate::queries::cycle::CYCLE_QUERY;
use crate::queries::cycle::CYCLES_QUERY;
use crate::queries::cycle::CycleResponse;
use crate::queries::cycle::CyclesResponse;
use crate::queries::cycle::CyclesVariables;
use crate::queries::issue::ISSUE_BATCH_UPDATE_LIMIT;
use crate::queries::issue::ISSUE_BATCH_UPDATE_MUTATION;
use crate::queries::issue::ISSUE_CREATE_MUTATION;
use crate::queries::issue::ISSUE_QUERY;
use crate::queries::issue::ISSUE_UPDATE_MUTATION;
use crate::queries::issue::ISSUES_QUERY;
use crate::queries::issue::IssueBatchUpdatePayloadResponse;
use crate::queries::issue::IssueBatchUpdateVariables;
use crate::queries::issue::IssueCreatePayloadResponse;
use crate::queries::issue::IssueCreateVariables;
use crate::queries::issue::IssuePayload;
use crate::queries::issue::IssueResponse;
use crate::queries::issue::IssueUpdatePayloadResponse;
use crate::queries::issue::IssueUpdateVariables;
use crate::queries::issue::IssuesResponse;
use crate::queries::issue::IssuesVariables;
use crate::queries::issue::SEARCH_ISSUES_QUERY;
use crate::queries::issue::SearchIssuesResponse;
use crate::queries::issue::SearchIssuesVariables;
use crate::queries::issue::resolve_issues_alias;
use crate::queries::issue::resolve_issues_query;
use crate::queries::label::LABELS_QUERY;
use crate::queries::label::LabelsResponse;
use crate::queries::label::LabelsVariables;
use crate::queries::project::PROJECT_QUERY;
use crate::queries::project::PROJECTS_QUERY;
use crate::queries::project::ProjectResponse;
use crate::queries::project::ProjectsResponse;
use crate::queries::project::ProjectsVariables;
use crate::queries::relation::ISSUE_RELATION_CREATE_MUTATION;
use crate::queries::relation::ISSUE_RELATION_DELETE_MUTATION;
use crate::queries::relation::ISSUE_RELATION_UPDATE_MUTATION;
use crate::queries::relation::ISSUE_RELATIONS_QUERY;
use crate::queries::relation::IssueRelationCreateResponse;
use crate::queries::relation::IssueRelationCreateVariables;
use crate::queries::relation::IssueRelationDeleteResponse;
use crate::queries::relation::IssueRelationUpdateResponse;
use crate::queries::relation::IssueRelationUpdateVariables;
use crate::queries::relation::IssueRelationsResponse;
use crate::queries::team::TEAM_QUERY;
use crate::queries::team::TEAMS_QUERY;
use crate::queries::team::TeamResponse;
use crate::queries::team::TeamsResponse;
use crate::queries::template::TEAM_TEMPLATES_QUERY;
use crate::queries::template::TEMPLATE_CREATE_MUTATION;
use crate::queries::template::TEMPLATE_DELETE_MUTATION;
use crate::queries::template::TEMPLATE_QUERY;
use crate::queries::template::TEMPLATE_UPDATE_MUTATION;
use crate::queries::template::TEMPLATES_QUERY;
use crate::queries::template::TeamTemplatesResponse;
use crate::queries::template::TemplateCreateResponse;
use crate::queries::template::TemplateCreateVariables;
use crate::queries::template::TemplateDeleteResponse;
use crate::queries::template::TemplateResponse;
use crate::queries::template::TemplateUpdateResponse;
use crate::queries::template::TemplateUpdateVariables;
use crate::queries::template::TemplatesResponse;
use crate::queries::user::USERS_QUERY;
use crate::queries::user::UsersResponse;
use crate::queries::user::UsersVariables;
use crate::queries::viewer::VIEWER_QUERY;
use crate::queries::viewer::ViewerResponse;
use crate::queries::workflow_state::WORKFLOW_STATES_QUERY;
use crate::queries::workflow_state::WorkflowStatesResponse;
use crate::queries::workflow_state::WorkflowStatesVariables;
use crate::types::Comment;
use crate::types::Cycle;
use crate::types::Issue;
use crate::types::IssueCreateInput;
use crate::types::IssueLabel;
use crate::types::IssueRef;
use crate::types::IssueRelation;
use crate::types::IssueRelationCreateInput;
use crate::types::IssueRelationUpdateInput;
use crate::types::IssueRelations;
use crate::types::IssueTemplate;
use crate::types::IssueUpdateInput;
use crate::types::Project;
use crate::types::Team;
use crate::types::TemplateCreateInput;
use crate::types::TemplateUpdateInput;
use crate::types::User;
use crate::types::WorkflowStateDetails;
use reqwest::StatusCode;
use reqwest::header::AUTHORIZATION;
use reqwest::header::CONTENT_TYPE;
use reqwest::header::HeaderMap;
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

const BASE_URL: &str = "https://api.linear.app";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Limit on a whole request, from connecting to reading the last byte.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// How many characters of an unparseable response body an error quotes.
const BODY_EXCERPT_CHARS: usize = 200;

#[derive(Debug, Serialize)]
struct GraphQlRequest<V> {
    query: String,
    variables: V,
}

#[derive(Debug, Deserialize)]
struct GraphQlResponse<T> {
    data: Option<T>,
    errors: Option<Vec<GraphQlError>>,
}

/// An HTTP client for requests to `url` that sends `headers` with each.
pub(crate) fn http_client(headers: HeaderMap, url: &str) -> Result<reqwest::Client, Error> {
    // Bundled Mozilla roots instead of the OS verifier: on macOS the OS
    // verifier asks trustd over XPC, which sandboxes may block. CAs that
    // exist only in the system keychain are therefore not trusted.
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|der| reqwest::Certificate::from_der(der).expect("bundled root is valid DER"));

    let mut builder = reqwest::Client::builder()
        .default_headers(headers)
        .tls_certs_only(roots)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT);
    if is_loopback(url) {
        // A proxy would look for the server on its own loopback interface.
        builder = builder.no_proxy();
    }
    Ok(builder.build()?)
}

/// Whether the host of `url` is a loopback IP address.
fn is_loopback(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.host_str()
            .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback())
    })
}

pub struct LinearClient {
    http: reqwest::Client,
    graphql_url: String,
}

impl LinearClient {
    /// A client for Linear's API.
    pub fn new(credential: &Credential) -> Result<Self, Error> {
        Self::with_base_url(credential, BASE_URL)
    }

    /// A client for the API at `base_url`, e.g. `http://127.0.0.1:8080`.
    ///
    /// The server at `base_url` receives the credential. Proxy settings are
    /// ignored if the host is a loopback IP address.
    pub fn with_base_url(credential: &Credential, base_url: &str) -> Result<Self, Error> {
        let mut authorization = HeaderValue::from_str(&credential.authorization())
            .map_err(|_| Error::InvalidCredential)?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(AUTHORIZATION, authorization);

        let graphql_url = format!("{}/graphql", base_url.trim_end_matches('/'));
        let http = http_client(headers, &graphql_url)?;
        Ok(Self { http, graphql_url })
    }

    async fn execute<V: Serialize, R: DeserializeOwned>(
        &self,
        query: &str,
        variables: V,
    ) -> Result<R, Error> {
        let request = GraphQlRequest {
            query: query.to_owned(),
            variables,
        };

        let response = self
            .http
            .post(&self.graphql_url)
            .json(&request)
            .send()
            .await?;
        let status = response.status();
        let body = response.bytes().await?;
        parse_response(status, &body)
    }

    pub async fn viewer(&self) -> Result<User, Error> {
        let response: ViewerResponse = self.execute(VIEWER_QUERY, serde_json::Value::Null).await?;
        Ok(response.viewer)
    }

    /// Lists users; deactivated users are only included when `include_disabled` is set.
    pub async fn users(
        &self,
        filter: Option<serde_json::Value>,
        include_disabled: bool,
        page: PageArgs,
    ) -> Result<Connection<User>, Error> {
        let response: UsersResponse = self
            .execute(
                USERS_QUERY,
                UsersVariables {
                    filter,
                    include_disabled,
                    page,
                },
            )
            .await?;
        Ok(response.users)
    }

    pub async fn issue(&self, id: &str) -> Result<Issue, Error> {
        let response: IssueResponse = self
            .execute(ISSUE_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.issue)
    }

    pub async fn issues(
        &self,
        filter: Option<serde_json::Value>,
        page: PageArgs,
    ) -> Result<Connection<Issue>, Error> {
        let response: IssuesResponse = self
            .execute(ISSUES_QUERY, IssuesVariables { filter, page })
            .await?;
        Ok(response.issues)
    }

    pub async fn search_issues(
        &self,
        term: &str,
        page: PageArgs,
    ) -> Result<Connection<Issue>, Error> {
        let response: SearchIssuesResponse = self
            .execute(
                SEARCH_ISSUES_QUERY,
                SearchIssuesVariables {
                    term: term.to_owned(),
                    page,
                },
            )
            .await?;
        Ok(response.search_issues)
    }

    pub async fn create_issue(&self, input: IssueCreateInput) -> Result<Issue, Error> {
        let response: IssueCreatePayloadResponse = self
            .execute(ISSUE_CREATE_MUTATION, IssueCreateVariables { input })
            .await?;
        issue_from_payload("issueCreate", response.issue_create)
    }

    pub async fn update_issue(&self, id: &str, input: IssueUpdateInput) -> Result<Issue, Error> {
        let response: IssueUpdatePayloadResponse = self
            .execute(
                ISSUE_UPDATE_MUTATION,
                IssueUpdateVariables {
                    id: id.to_owned(),
                    input,
                },
            )
            .await?;
        issue_from_payload("issueUpdate", response.issue_update)
    }

    /// Applies the same update to up to [`ISSUE_BATCH_UPDATE_LIMIT`] issues.
    ///
    /// `ids` must be UUIDs; see [`Self::resolve_issues`].
    pub async fn batch_update_issues(
        &self,
        ids: &[String],
        input: &IssueUpdateInput,
    ) -> Result<Vec<Issue>, Error> {
        let response: IssueBatchUpdatePayloadResponse = self
            .execute(
                ISSUE_BATCH_UPDATE_MUTATION,
                IssueBatchUpdateVariables { ids, input },
            )
            .await?;
        let payload = response.issue_batch_update;
        ensure_success("issueBatchUpdate", payload.success)?;
        Ok(payload.issues)
    }

    /// Looks up issues by ID or identifier, returned in the order given.
    ///
    /// Errors name the ID they concern, e.g. `ENG-999: Entity not found`.
    pub async fn resolve_issues(&self, ids: &[String]) -> Result<Vec<IssueRef>, Error> {
        let mut resolved = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(ISSUE_BATCH_UPDATE_LIMIT) {
            let variables: serde_json::Map<String, serde_json::Value> = chunk
                .iter()
                .enumerate()
                .map(|(i, id)| (resolve_issues_alias(i), id.clone().into()))
                .collect();
            let result: Result<HashMap<String, IssueRef>, Error> = self
                .execute(&resolve_issues_query(chunk.len()), variables)
                .await;
            let mut by_alias = match result {
                Ok(by_alias) => by_alias,
                Err(Error::GraphQl(errors)) => {
                    return Err(Error::GraphQl(
                        errors
                            .into_iter()
                            .map(|e| name_resolved_issue(e, chunk))
                            .collect(),
                    ));
                }
                Err(e) => return Err(e),
            };
            for i in 0..chunk.len() {
                resolved.push(
                    by_alias
                        .remove(&resolve_issues_alias(i))
                        .ok_or(Error::NoData)?,
                );
            }
        }
        Ok(resolved)
    }

    // ── Issue relations ─────────────────────────────────────────────────

    pub async fn issue_relations(&self, id: &str) -> Result<IssueRelations, Error> {
        let response: IssueRelationsResponse = self
            .execute(ISSUE_RELATIONS_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.issue)
    }

    pub async fn create_issue_relation(
        &self,
        input: IssueRelationCreateInput,
    ) -> Result<IssueRelation, Error> {
        let response: IssueRelationCreateResponse = self
            .execute(
                ISSUE_RELATION_CREATE_MUTATION,
                IssueRelationCreateVariables { input },
            )
            .await?;
        let payload = response.issue_relation_create;
        ensure_success("issueRelationCreate", payload.success)?;
        Ok(payload.issue_relation)
    }

    pub async fn update_issue_relation(
        &self,
        id: &str,
        input: IssueRelationUpdateInput,
    ) -> Result<IssueRelation, Error> {
        let response: IssueRelationUpdateResponse = self
            .execute(
                ISSUE_RELATION_UPDATE_MUTATION,
                IssueRelationUpdateVariables {
                    id: id.to_owned(),
                    input,
                },
            )
            .await?;
        let payload = response.issue_relation_update;
        ensure_success("issueRelationUpdate", payload.success)?;
        Ok(payload.issue_relation)
    }

    pub async fn delete_issue_relation(&self, id: &str) -> Result<DeletePayload, Error> {
        let response: IssueRelationDeleteResponse = self
            .execute(
                ISSUE_RELATION_DELETE_MUTATION,
                IdVariable { id: id.to_owned() },
            )
            .await?;
        let payload = response.issue_relation_delete;
        ensure_success("issueRelationDelete", payload.success)?;
        Ok(payload)
    }

    // ── Teams ───────────────────────────────────────────────────────────

    pub async fn team(&self, id: &str) -> Result<Team, Error> {
        let response: TeamResponse = self
            .execute(TEAM_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.team)
    }

    pub async fn teams(&self, page: PageArgs) -> Result<Connection<Team>, Error> {
        let response: TeamsResponse = self.execute(TEAMS_QUERY, page).await?;
        Ok(response.teams)
    }

    // ── Labels ──────────────────────────────────────────────────────────

    pub async fn labels(
        &self,
        filter: Option<serde_json::Value>,
        page: PageArgs,
    ) -> Result<Connection<IssueLabel>, Error> {
        let response: LabelsResponse = self
            .execute(LABELS_QUERY, LabelsVariables { filter, page })
            .await?;
        Ok(response.issue_labels)
    }

    // ── Workflow states ─────────────────────────────────────────────────

    pub async fn workflow_states(
        &self,
        filter: Option<serde_json::Value>,
        page: PageArgs,
    ) -> Result<Connection<WorkflowStateDetails>, Error> {
        let response: WorkflowStatesResponse = self
            .execute(
                WORKFLOW_STATES_QUERY,
                WorkflowStatesVariables { filter, page },
            )
            .await?;
        Ok(response.workflow_states)
    }

    // ── Projects ────────────────────────────────────────────────────────

    pub async fn project(&self, id: &str) -> Result<Project, Error> {
        let response: ProjectResponse = self
            .execute(PROJECT_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.project)
    }

    pub async fn projects(
        &self,
        filter: Option<serde_json::Value>,
        page: PageArgs,
    ) -> Result<Connection<Project>, Error> {
        let response: ProjectsResponse = self
            .execute(PROJECTS_QUERY, ProjectsVariables { filter, page })
            .await?;
        Ok(response.projects)
    }

    // ── Cycles ──────────────────────────────────────────────────────────

    pub async fn cycle(&self, id: &str) -> Result<Cycle, Error> {
        let response: CycleResponse = self
            .execute(CYCLE_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.cycle)
    }

    pub async fn cycles(
        &self,
        filter: Option<serde_json::Value>,
        page: PageArgs,
    ) -> Result<Connection<Cycle>, Error> {
        let response: CyclesResponse = self
            .execute(CYCLES_QUERY, CyclesVariables { filter, page })
            .await?;
        Ok(response.cycles)
    }

    // ── Comments ────────────────────────────────────────────────────────

    pub async fn issue_comments(
        &self,
        issue_id: &str,
        page: PageArgs,
    ) -> Result<Connection<Comment>, Error> {
        let response: IssueCommentsResponse = self
            .execute(
                ISSUE_COMMENTS_QUERY,
                IssueCommentsVariables {
                    id: issue_id.to_owned(),
                    page,
                },
            )
            .await?;
        Ok(response.issue.comments)
    }

    pub async fn create_comment(&self, issue_id: &str, body: &str) -> Result<Comment, Error> {
        let response: CommentCreateResponse = self
            .execute(
                COMMENT_CREATE_MUTATION,
                CommentCreateVariables {
                    input: CommentCreateInput {
                        issue_id: issue_id.to_owned(),
                        body: body.to_owned(),
                    },
                },
            )
            .await?;
        let payload = response.comment_create;
        ensure_success("commentCreate", payload.success)?;
        Ok(payload.comment)
    }

    // ── Templates ───────────────────────────────────────────────────────

    pub async fn template(&self, id: &str) -> Result<IssueTemplate, Error> {
        let response: TemplateResponse = self
            .execute(TEMPLATE_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.template)
    }

    pub async fn templates(&self) -> Result<Vec<IssueTemplate>, Error> {
        let response: TemplatesResponse = self
            .execute(TEMPLATES_QUERY, serde_json::Value::Null)
            .await?;
        Ok(response.templates)
    }

    pub async fn team_templates(
        &self,
        team_id: &str,
        page: PageArgs,
    ) -> Result<Connection<IssueTemplate>, Error> {
        #[derive(Serialize)]
        struct Vars {
            id: String,
            #[serde(flatten)]
            page: PageArgs,
        }
        let response: TeamTemplatesResponse = self
            .execute(
                TEAM_TEMPLATES_QUERY,
                Vars {
                    id: team_id.to_owned(),
                    page,
                },
            )
            .await?;
        Ok(response.team.templates)
    }

    pub async fn create_template(
        &self,
        input: TemplateCreateInput,
    ) -> Result<IssueTemplate, Error> {
        let response: TemplateCreateResponse = self
            .execute(TEMPLATE_CREATE_MUTATION, TemplateCreateVariables { input })
            .await?;
        let payload = response.template_create;
        ensure_success("templateCreate", payload.success)?;
        Ok(payload.template)
    }

    pub async fn update_template(
        &self,
        id: &str,
        input: TemplateUpdateInput,
    ) -> Result<IssueTemplate, Error> {
        let response: TemplateUpdateResponse = self
            .execute(
                TEMPLATE_UPDATE_MUTATION,
                TemplateUpdateVariables {
                    id: id.to_owned(),
                    input,
                },
            )
            .await?;
        let payload = response.template_update;
        ensure_success("templateUpdate", payload.success)?;
        Ok(payload.template)
    }

    pub async fn delete_template(&self, id: &str) -> Result<DeletePayload, Error> {
        let response: TemplateDeleteResponse = self
            .execute(TEMPLATE_DELETE_MUTATION, IdVariable { id: id.to_owned() })
            .await?;
        let payload = response.template_delete;
        ensure_success("templateDelete", payload.success)?;
        Ok(payload)
    }
}

/// Interprets a response to a GraphQL request.
///
/// The body is parsed as GraphQL whatever the status, since Linear reports
/// GraphQL errors with non-2xx statuses such as 400.
fn parse_response<R: DeserializeOwned>(status: StatusCode, body: &[u8]) -> Result<R, Error> {
    match serde_json::from_slice::<GraphQlResponse<R>>(body) {
        Ok(GraphQlResponse {
            errors: Some(errors),
            ..
        }) if !errors.is_empty() => Err(Error::GraphQl(errors)),
        Ok(GraphQlResponse {
            data: Some(data), ..
        }) => Ok(data),
        Ok(_) if status.is_success() => Err(Error::NoData),
        // A JSON body from a successful response that doesn't match the
        // expected shape points at the query or its types, not the transport.
        Err(e) if status.is_success() && is_json(body) => Err(Error::Deserialize(e)),
        Ok(_) | Err(_) => Err(unexpected_response(status, body)),
    }
}

fn is_json(body: &[u8]) -> bool {
    serde_json::from_slice::<serde::de::IgnoredAny>(body).is_ok()
}

pub(crate) fn unexpected_response(status: StatusCode, body: &[u8]) -> Error {
    Error::UnexpectedResponse {
        status: status.as_u16(),
        body: excerpt(body),
    }
}

/// The first [`BODY_EXCERPT_CHARS`] characters of `body`, decoded as lossy
/// UTF-8, followed by `…` if anything was cut.
fn excerpt(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let text = text.trim();
    match text.char_indices().nth(BODY_EXCERPT_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Fails with [`Error::MutationFailed`] if `mutation`'s payload reported
/// `success: false`.
fn ensure_success(mutation: &'static str, success: bool) -> Result<(), Error> {
    if success {
        Ok(())
    } else {
        Err(Error::MutationFailed(mutation))
    }
}

/// The issue in a successful `mutation`'s payload.
fn issue_from_payload(mutation: &'static str, payload: IssuePayload) -> Result<Issue, Error> {
    ensure_success(mutation, payload.success)?;
    payload.issue.ok_or(Error::MissingEntity {
        mutation,
        entity: "issue",
    })
}

/// Prefixes an error from [`LinearClient::resolve_issues`] with the ID whose
/// alias appears in its path.
fn name_resolved_issue(mut error: GraphQlError, ids: &[String]) -> GraphQlError {
    let id = error
        .path
        .first()
        .and_then(|alias| alias.as_str())
        .and_then(|alias| (0..ids.len()).find(|&i| resolve_issues_alias(i) == alias))
        .map(|i| &ids[i]);
    if let Some(id) = id {
        error.message = format!("{id}: {}", error.message);
        if let Some(message) = &mut error.user_presentable_message {
            *message = format!("{id}: {message}");
        }
    }
    error
}

#[cfg(test)]
mod tests {
    use super::*;
    use mock_server::MockServer;
    use mock_server::REFUSING_URL;
    use mock_server::Reply;
    use serde_json::json;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Viewer {
        id: String,
    }

    fn parse(status: u16, body: &str) -> Result<Viewer, Error> {
        parse_response(StatusCode::from_u16(status).unwrap(), body.as_bytes())
    }

    #[test]
    fn credential_with_a_newline_is_an_error() {
        let credential = Credential::ApiKey("lin_api_abc\nxyz".to_owned());
        let error = LinearClient::new(&credential).err().unwrap();
        assert!(matches!(error, Error::InvalidCredential));
        assert!(!error.to_string().contains("lin_api_abc"));
    }

    fn issue_payload(json: &str) -> IssuePayload {
        serde_json::from_str(json).unwrap()
    }

    const ISSUE_JSON: &str = r#"{
        "id": "i1",
        "identifier": "ENG-1",
        "title": "Title",
        "description": null,
        "priority": 0,
        "priorityLabel": "No priority",
        "state": {"id": "s1", "name": "Todo", "type": "unstarted", "color": "gray"},
        "assignee": null,
        "team": {"id": "t1", "name": "Engineering", "key": "ENG"},
        "project": null,
        "labels": {"nodes": []},
        "url": "https://linear.app/x/issue/ENG-1",
        "dueDate": null,
        "estimate": null,
        "branchName": "eng-1-title",
        "createdAt": "2026-01-01T00:00:00.000Z",
        "updatedAt": "2026-01-01T00:00:00.000Z"
    }"#;

    #[test]
    fn successful_payload_yields_its_issue() {
        let payload = issue_payload(&format!(r#"{{"success":true,"issue":{ISSUE_JSON}}}"#));
        let issue = issue_from_payload("issueCreate", payload).unwrap();
        assert_eq!(issue.identifier, "ENG-1");
    }

    #[test]
    fn unsuccessful_payload_is_an_error_even_with_an_issue() {
        let payload = issue_payload(&format!(r#"{{"success":false,"issue":{ISSUE_JSON}}}"#));
        let error = issue_from_payload("issueUpdate", payload).unwrap_err();
        assert_eq!(error.to_string(), "issueUpdate reported success: false");
    }

    #[test]
    fn successful_payload_without_an_issue_is_an_error() {
        let payload = issue_payload(r#"{"success":true,"issue":null}"#);
        let error = issue_from_payload("issueCreate", payload).unwrap_err();
        assert_eq!(error.to_string(), "issueCreate returned no issue");
    }

    #[test]
    fn ensure_success_names_the_mutation() {
        assert!(ensure_success("templateDelete", true).is_ok());
        let error = ensure_success("templateDelete", false).unwrap_err();
        assert!(matches!(error, Error::MutationFailed("templateDelete")));
    }

    #[test]
    fn resolved_issue_errors_name_the_issue() {
        let error: GraphQlError = serde_json::from_str(&format!(
            r#"{{
                "message": "Entity not found: Issue",
                "path": ["{}"],
                "extensions": {{"userPresentableMessage": "Could not find referenced Issue."}}
            }}"#,
            resolve_issues_alias(1)
        ))
        .unwrap();
        let ids = ["ENG-1".to_owned(), "ENG-999".to_owned()];
        let error = name_resolved_issue(error, &ids);
        assert_eq!(error.message, "ENG-999: Entity not found: Issue");
        assert_eq!(
            error.to_string(),
            "ENG-999: Could not find referenced Issue."
        );
    }

    #[test]
    fn data_is_returned() {
        let viewer = parse(200, r#"{"data":{"id":"u1"}}"#).unwrap();
        assert_eq!(
            viewer,
            Viewer {
                id: "u1".to_owned()
            }
        );
    }

    #[test]
    fn graphql_errors_are_returned_whatever_the_status() {
        let body = r#"{"data":null,"errors":[{"message":"Entity not found"}]}"#;
        for status in [200, 400] {
            let error = parse(status, body).unwrap_err();
            assert!(matches!(error, Error::GraphQl(ref errors) if errors.len() == 1));
        }
    }

    #[test]
    fn missing_data_on_success_is_no_data() {
        assert!(matches!(parse(200, "{}").unwrap_err(), Error::NoData));
    }

    #[test]
    fn mismatched_json_on_success_is_a_deserialize_error() {
        let error = parse(200, r#"{"data":{"name":"x"}}"#).unwrap_err();
        assert!(matches!(error, Error::Deserialize(_)));
    }

    #[test]
    fn non_json_body_reports_status_and_body() {
        let error = parse(502, "<html>Bad Gateway</html>").unwrap_err();
        assert_eq!(
            error.to_string(),
            "unexpected response (HTTP 502): <html>Bad Gateway</html>"
        );
    }

    #[test]
    fn non_json_body_on_success_is_unexpected() {
        let error = parse(200, "<html>Sign in</html>").unwrap_err();
        assert!(matches!(
            error,
            Error::UnexpectedResponse { status: 200, .. }
        ));
    }

    #[test]
    fn non_graphql_json_on_failure_is_unexpected() {
        let error = parse(503, r#"{"error":"unavailable"}"#).unwrap_err();
        assert!(matches!(
            error,
            Error::UnexpectedResponse { status: 503, .. }
        ));
    }

    #[test]
    fn short_body_is_quoted_whole() {
        assert_eq!(excerpt(b"  short\n"), "short");
    }

    #[test]
    fn long_body_is_cut_after_200_chars() {
        let body = "é".repeat(BODY_EXCERPT_CHARS + 1);
        let excerpt = excerpt(body.as_bytes());
        assert_eq!(excerpt, format!("{}…", "é".repeat(BODY_EXCERPT_CHARS)));
    }

    #[test]
    fn body_of_exactly_200_chars_is_not_marked_as_cut() {
        let body = "a".repeat(BODY_EXCERPT_CHARS);
        assert_eq!(excerpt(body.as_bytes()), body);
    }

    #[test]
    fn invalid_utf8_is_decoded_lossily() {
        assert_eq!(excerpt(b"ok \xff"), "ok \u{fffd}");
    }

    #[test]
    fn requests_go_to_linear_by_default() {
        let credential = Credential::ApiKey("key".to_owned());
        let client = LinearClient::new(&credential).unwrap();
        assert_eq!(client.graphql_url, "https://api.linear.app/graphql");
    }

    #[test]
    fn only_loopback_ip_addresses_are_loopback() {
        for url in ["http://127.0.0.1:8080", "http://[::1]:8080/graphql"] {
            assert!(is_loopback(url), "{url}");
        }
        for url in [BASE_URL, "http://192.0.2.1", "http://[2001:db8::1]", "x"] {
            assert!(!is_loopback(url), "{url}");
        }
    }

    fn client(base_url: &str) -> LinearClient {
        let credential = Credential::ApiKey("lin_api_abc".to_owned());
        LinearClient::with_base_url(&credential, base_url).unwrap()
    }

    async fn execute(server: &MockServer) -> Result<Viewer, Error> {
        client(&server.url())
            .execute("query Q($n: Int!) { q }", json!({ "n": 1 }))
            .await
    }

    #[tokio::test]
    async fn execute_posts_the_query_and_returns_the_data() {
        let server = MockServer::start([Reply::ok(r#"{"data":{"id":"u1"}}"#)]).await;
        assert_eq!(execute(&server).await.unwrap().id, "u1");

        let [request] = server.requests().try_into().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/graphql");
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert_eq!(request.header("authorization"), Some("lin_api_abc"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&request.body).unwrap(),
            json!({ "query": "query Q($n: Int!) { q }", "variables": { "n": 1 } })
        );
    }

    #[tokio::test]
    async fn execute_sends_an_access_token_as_bearer() {
        let server = MockServer::start([Reply::ok(r#"{"data":{"id":"u1"}}"#)]).await;
        let credential = Credential::AccessToken("lin_oauth_abc".to_owned());
        // A trailing slash must not end up doubled in the path.
        let base_url = format!("{}/", server.url());
        let client = LinearClient::with_base_url(&credential, &base_url).unwrap();
        let _: Viewer = client.execute("{ q }", json!({})).await.unwrap();

        let [request] = server.requests().try_into().unwrap();
        assert_eq!(request.path, "/graphql");
        assert_eq!(
            request.header("authorization"),
            Some("Bearer lin_oauth_abc")
        );
    }

    #[tokio::test]
    async fn execute_returns_graphql_errors() {
        let server = MockServer::start([Reply::Response {
            status: 400,
            body: r#"{"errors":[{"message":"Boom","path":["q"]}]}"#.to_owned(),
        }])
        .await;
        let error = execute(&server).await.unwrap_err();
        assert_eq!(error.to_string(), "GraphQL error: Boom");
        assert!(matches!(error, Error::GraphQl(errors) if errors[0].path == ["q"]));
    }

    #[tokio::test]
    async fn execute_quotes_an_html_error_page() {
        let server = MockServer::start([Reply::Response {
            status: 502,
            body: "<html>Bad Gateway</html>".to_owned(),
        }])
        .await;
        let error = execute(&server).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "unexpected response (HTTP 502): <html>Bad Gateway</html>"
        );
    }

    /// The part of the JSON that arrives is valid on its own, so only the
    /// missing bytes can make this fail.
    #[tokio::test]
    async fn execute_fails_on_a_truncated_response() {
        let server = MockServer::start([Reply::Truncated {
            body: r#"{"data":{"id":"u1"}}"#.to_owned(),
        }])
        .await;
        let error = execute(&server).await.unwrap_err();
        assert!(matches!(error, Error::Http(ref e) if !e.is_connect()));
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn execute_does_not_resend_after_a_lost_connection() {
        let server = MockServer::start([Reply::Disconnect]).await;
        let error = execute(&server).await.unwrap_err();
        assert!(matches!(error, Error::Http(ref e) if !e.is_connect()));
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn execute_reports_a_refused_connection() {
        let result: Result<Viewer, Error> = client(REFUSING_URL).execute("{ q }", json!({})).await;
        assert!(matches!(result.unwrap_err(), Error::Http(e) if e.is_connect()));
    }

    fn identifiers(count: usize) -> Vec<String> {
        (1..=count).map(|n| format!("ENG-{n}")).collect()
    }

    /// A response that resolves `ids`, listed in reverse so that their order
    /// can't come from the response.
    fn resolved(ids: &[String]) -> Reply {
        let fields: Vec<String> = ids
            .iter()
            .enumerate()
            .rev()
            .map(|(i, id)| {
                let alias = resolve_issues_alias(i);
                let team = r#"{"id":"t1","name":"Engineering","key":"ENG"}"#;
                format!(r#""{alias}":{{"id":"uuid-{id}","identifier":"{id}","team":{team}}}"#)
            })
            .collect();
        Reply::ok(format!(r#"{{"data":{{{}}}}}"#, fields.join(",")))
    }

    async fn resolve(server: &MockServer, ids: &[String]) -> Result<Vec<String>, Error> {
        let issues = client(&server.url()).resolve_issues(ids).await?;
        Ok(issues.into_iter().map(|issue| issue.identifier).collect())
    }

    #[tokio::test]
    async fn issues_are_resolved_in_the_order_given() {
        let ids = ["ENG-3", "ENG-1", "ENG-2"].map(str::to_owned);
        let server = MockServer::start([resolved(&ids)]).await;
        assert_eq!(resolve(&server, &ids).await.unwrap(), ids);
    }

    #[tokio::test]
    async fn issues_are_resolved_in_chunks() {
        let ids = identifiers(ISSUE_BATCH_UPDATE_LIMIT + 2);
        let (first, second) = ids.split_at(ISSUE_BATCH_UPDATE_LIMIT);
        let server = MockServer::start([resolved(first), resolved(second)]).await;
        assert_eq!(resolve(&server, &ids).await.unwrap(), ids);

        let sent: Vec<serde_json::Value> = server
            .requests()
            .iter()
            .map(|request| serde_json::from_str(&request.body).unwrap())
            .collect();
        assert_eq!(sent.len(), 2);
        assert_eq!(
            sent[0]["variables"].as_object().unwrap().len(),
            ISSUE_BATCH_UPDATE_LIMIT
        );
        assert_eq!(
            sent[1]["variables"],
            json!({ "i0": "ENG-51", "i1": "ENG-52" })
        );
        assert_eq!(sent[1]["query"], resolve_issues_query(2));
    }

    #[tokio::test]
    async fn no_issues_are_resolved_without_a_request() {
        let server = MockServer::start([]).await;
        assert!(resolve(&server, &[]).await.unwrap().is_empty());
        assert!(server.requests().is_empty());
    }

    /// Aliases restart in each chunk, so the error must be matched against the
    /// IDs of the chunk it came from.
    #[tokio::test]
    async fn missing_issue_in_a_later_chunk_is_named() {
        let ids = identifiers(ISSUE_BATCH_UPDATE_LIMIT * 2 + 1);
        let server = MockServer::start([
            resolved(&ids[..ISSUE_BATCH_UPDATE_LIMIT]),
            Reply::ok(
                r#"{"data":null,"errors":[{"message":"Entity not found: Issue","path":["i1"]}]}"#,
            ),
        ])
        .await;
        let error = resolve(&server, &ids).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "GraphQL error: ENG-52: Entity not found: Issue"
        );
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn issue_left_out_of_the_response_is_an_error() {
        let ids = identifiers(2);
        let server = MockServer::start([resolved(&ids[..1])]).await;
        let error = resolve(&server, &ids).await.unwrap_err();
        assert!(matches!(error, Error::NoData));
    }
}
