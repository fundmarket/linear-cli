use crate::pagination::Connection;
use crate::pagination::PageArgs;
use crate::types::comment::Comment;
use serde::Deserialize;
use serde::Serialize;

pub const ISSUE_COMMENTS_QUERY: &str = r#"
    query IssueComments($id: String!, $first: Int, $after: String, $last: Int, $before: String) {
        issue(id: $id) {
            comments(first: $first, after: $after, last: $last, before: $before) {
                nodes {
                    id body user { id name displayName }
                    createdAt updatedAt editedAt url
                }
                pageInfo { hasNextPage endCursor hasPreviousPage startCursor }
            }
        }
    }
"#;

pub const COMMENT_CREATE_MUTATION: &str = r#"
    mutation CommentCreate($input: CommentCreateInput!) {
        commentCreate(input: $input) {
            success
            comment {
                id body user { id name displayName }
                createdAt updatedAt editedAt url
            }
        }
    }
"#;

#[derive(Debug, Deserialize)]
pub struct IssueCommentsResponse {
    pub issue: IssueWithComments,
}

#[derive(Debug, Deserialize)]
pub struct IssueWithComments {
    pub comments: Connection<Comment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentCreateResponse {
    pub comment_create: CommentPayload,
}

#[derive(Debug, Deserialize)]
pub struct CommentPayload {
    pub success: bool,
    pub comment: Comment,
}

#[derive(Debug, Serialize)]
pub struct IssueCommentsVariables {
    pub id: String,
    #[serde(flatten)]
    pub page: PageArgs,
}

#[derive(Debug, Serialize)]
pub struct CommentCreateVariables {
    pub input: CommentCreateInput,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentCreateInput {
    pub issue_id: String,
    pub body: String,
}
