use crate::credential::Credential;
use crate::error::Error;
use crate::error::GraphQlError;
use crate::pagination::Connection;
use crate::queries::comment::COMMENT_CREATE_MUTATION;
use crate::queries::comment::CommentCreateInput;
use crate::queries::comment::CommentCreateResponse;
use crate::queries::comment::CommentCreateVariables;
use crate::queries::comment::ISSUE_COMMENTS_QUERY;
use crate::queries::comment::IssueCommentsResponse;
use crate::queries::comment::IssueCommentsVariables;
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
use crate::queries::issue::ISSUE_WITH_TEAM_STATES_QUERY;
use crate::queries::issue::ISSUES_QUERY;
use crate::queries::issue::IdVariable;
use crate::queries::issue::IdVariable as TemplateIdVariable;
use crate::queries::issue::IssueBatchUpdatePayloadResponse;
use crate::queries::issue::IssueBatchUpdateVariables;
use crate::queries::issue::IssueCreatePayloadResponse;
use crate::queries::issue::IssueCreateVariables;
use crate::queries::issue::IssueResponse;
use crate::queries::issue::IssueUpdatePayloadResponse;
use crate::queries::issue::IssueUpdateVariables;
use crate::queries::issue::IssueWithTeamStatesResponse;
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
use crate::queries::relation::ISSUE_RELATIONS_QUERY;
use crate::queries::relation::IssueRelationCreateResponse;
use crate::queries::relation::IssueRelationCreateVariables;
use crate::queries::relation::IssueRelationDeleteResponse;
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
use crate::types::IssueRelations;
use crate::types::IssueTemplate;
use crate::types::IssueUpdateInput;
use crate::types::Project;
use crate::types::Team;
use crate::types::TemplateCreateInput;
use crate::types::TemplateUpdateInput;
use crate::types::User;
use crate::types::WorkflowState;
use crate::types::WorkflowStateDetails;
use reqwest::header::AUTHORIZATION;
use reqwest::header::CONTENT_TYPE;
use reqwest::header::HeaderMap;
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;

const API_URL: &str = "https://api.linear.app/graphql";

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

pub struct LinearClient {
    http: reqwest::Client,
}

impl LinearClient {
    pub fn new(credential: &Credential) -> Self {
        let mut authorization = HeaderValue::from_str(&credential.authorization())
            .expect("credential contains invalid header characters");
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(AUTHORIZATION, authorization);

        // Bundled Mozilla roots instead of the OS verifier: on macOS the OS
        // verifier asks trustd over XPC, which sandboxes may block. CAs that
        // exist only in the system keychain are therefore not trusted.
        let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .map(|der| reqwest::Certificate::from_der(der).expect("bundled root is valid DER"));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .tls_certs_only(roots)
            .build()
            .expect("failed to build HTTP client");

        Self { http }
    }

    pub async fn execute<V: Serialize, R: DeserializeOwned>(
        &self,
        query: &str,
        variables: V,
    ) -> Result<R, Error> {
        let request = GraphQlRequest {
            query: query.to_owned(),
            variables,
        };

        let response = self.http.post(API_URL).json(&request).send().await?;
        let body = response.bytes().await?;
        let graphql: GraphQlResponse<R> = serde_json::from_slice(&body)?;

        if let Some(errors) = graphql.errors
            && !errors.is_empty()
        {
            return Err(Error::GraphQl(errors));
        }

        graphql.data.ok_or(Error::NoData)
    }

    pub async fn viewer(&self) -> Result<User, Error> {
        let response: ViewerResponse = self.execute(VIEWER_QUERY, serde_json::Value::Null).await?;
        Ok(response.viewer)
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
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<Issue>, Error> {
        let response: IssuesResponse = self
            .execute(
                ISSUES_QUERY,
                IssuesVariables {
                    filter,
                    first,
                    after,
                },
            )
            .await?;
        Ok(response.issues)
    }

    pub async fn search_issues(
        &self,
        term: &str,
        first: Option<i32>,
    ) -> Result<Connection<Issue>, Error> {
        let response: SearchIssuesResponse = self
            .execute(
                SEARCH_ISSUES_QUERY,
                SearchIssuesVariables {
                    term: term.to_owned(),
                    first,
                    after: None,
                },
            )
            .await?;
        Ok(response.search_issues)
    }

    pub async fn create_issue(&self, input: IssueCreateInput) -> Result<Issue, Error> {
        let response: IssueCreatePayloadResponse = self
            .execute(ISSUE_CREATE_MUTATION, IssueCreateVariables { input })
            .await?;
        Ok(response.issue_create.issue)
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
        Ok(response.issue_update.issue)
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
        Ok(response.issue_batch_update.issues)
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

    pub async fn issue_team_states(&self, id: &str) -> Result<Vec<WorkflowState>, Error> {
        let response: IssueWithTeamStatesResponse = self
            .execute(
                ISSUE_WITH_TEAM_STATES_QUERY,
                IdVariable { id: id.to_owned() },
            )
            .await?;
        Ok(response.issue.team.states.nodes)
    }

    // ── Issue relations ─────────────────────────────────────────────────

    pub async fn issue_relations(&self, id: &str) -> Result<IssueRelations, Error> {
        let response: IssueRelationsResponse = self
            .execute(ISSUE_RELATIONS_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(IssueRelations {
            relations: response.issue.relations.nodes,
            inverse_relations: response.issue.inverse_relations.nodes,
        })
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
        Ok(response.issue_relation_create.issue_relation)
    }

    pub async fn delete_issue_relation(&self, id: &str) -> Result<bool, Error> {
        let response: IssueRelationDeleteResponse = self
            .execute(
                ISSUE_RELATION_DELETE_MUTATION,
                IdVariable { id: id.to_owned() },
            )
            .await?;
        Ok(response.issue_relation_delete.success)
    }

    // ── Teams ───────────────────────────────────────────────────────────

    pub async fn team(&self, id: &str) -> Result<Team, Error> {
        let response: TeamResponse = self
            .execute(TEAM_QUERY, IdVariable { id: id.to_owned() })
            .await?;
        Ok(response.team)
    }

    pub async fn teams(&self, first: Option<i32>) -> Result<Connection<Team>, Error> {
        #[derive(Serialize)]
        struct Vars {
            #[serde(skip_serializing_if = "Option::is_none")]
            first: Option<i32>,
        }
        let response: TeamsResponse = self.execute(TEAMS_QUERY, Vars { first }).await?;
        Ok(response.teams)
    }

    // ── Labels ──────────────────────────────────────────────────────────

    pub async fn labels(
        &self,
        filter: Option<serde_json::Value>,
        first: Option<i32>,
    ) -> Result<Connection<IssueLabel>, Error> {
        let response: LabelsResponse = self
            .execute(LABELS_QUERY, LabelsVariables { filter, first })
            .await?;
        Ok(response.issue_labels)
    }

    // ── Workflow states ─────────────────────────────────────────────────

    pub async fn workflow_states(
        &self,
        filter: Option<serde_json::Value>,
        first: Option<i32>,
    ) -> Result<Connection<WorkflowStateDetails>, Error> {
        let response: WorkflowStatesResponse = self
            .execute(
                WORKFLOW_STATES_QUERY,
                WorkflowStatesVariables { filter, first },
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
        first: Option<i32>,
    ) -> Result<Connection<Project>, Error> {
        let response: ProjectsResponse = self
            .execute(PROJECTS_QUERY, ProjectsVariables { filter, first })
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
        first: Option<i32>,
    ) -> Result<Connection<Cycle>, Error> {
        let response: CyclesResponse = self
            .execute(CYCLES_QUERY, CyclesVariables { filter, first })
            .await?;
        Ok(response.cycles)
    }

    // ── Comments ────────────────────────────────────────────────────────

    pub async fn issue_comments(
        &self,
        issue_id: &str,
        first: Option<i32>,
    ) -> Result<Connection<Comment>, Error> {
        let response: IssueCommentsResponse = self
            .execute(
                ISSUE_COMMENTS_QUERY,
                IssueCommentsVariables {
                    id: issue_id.to_owned(),
                    first,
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
        Ok(response.comment_create.comment)
    }

    // ── Templates ───────────────────────────────────────────────────────

    pub async fn template(&self, id: &str) -> Result<IssueTemplate, Error> {
        let response: TemplateResponse = self
            .execute(TEMPLATE_QUERY, TemplateIdVariable { id: id.to_owned() })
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
        first: Option<i32>,
    ) -> Result<Connection<IssueTemplate>, Error> {
        #[derive(Serialize)]
        struct Vars {
            id: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            first: Option<i32>,
        }
        let response: TeamTemplatesResponse = self
            .execute(
                TEAM_TEMPLATES_QUERY,
                Vars {
                    id: team_id.to_owned(),
                    first,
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
        Ok(response.template_create.template)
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
        Ok(response.template_update.template)
    }

    pub async fn delete_template(&self, id: &str) -> Result<bool, Error> {
        let response: TemplateDeleteResponse = self
            .execute(
                TEMPLATE_DELETE_MUTATION,
                TemplateIdVariable { id: id.to_owned() },
            )
            .await?;
        Ok(response.template_delete.success)
    }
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
    }
    error
}
