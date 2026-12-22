//! The fields selected for each type, one macro per type.
//!
//! They are macros rather than constants because `concat!`, which assembles
//! each operation into one complete document at compile time, accepts only
//! literals. They are in scope in every module declared after this one.

macro_rules! page_info {
    () => {
        "pageInfo { hasNextPage endCursor hasPreviousPage startCursor }"
    };
}

macro_rules! delete_payload_fields {
    () => {
        "entityId lastSyncId success"
    };
}

macro_rules! team_summary_fields {
    () => {
        "id name key"
    };
}

macro_rules! user_summary_fields {
    () => {
        "id name displayName"
    };
}

macro_rules! workflow_state_fields {
    () => {
        "id name type color"
    };
}

macro_rules! workflow_state_details_fields {
    () => {
        concat!(
            workflow_state_fields!(),
            " description position",
            " team { ",
            team_summary_fields!(),
            " }",
        )
    };
}

macro_rules! issue_fields {
    () => {
        concat!(
            "id identifier title description priority priorityLabel",
            " state { ",
            workflow_state_fields!(),
            " } assignee { ",
            user_summary_fields!(),
            " } team { ",
            team_summary_fields!(),
            " } project { id name }",
            " labels { nodes { id name } }",
            " url dueDate estimate branchName createdAt updatedAt",
        )
    };
}

macro_rules! issue_ref_fields {
    () => {
        concat!("id identifier team { ", team_summary_fields!(), " }")
    };
}

macro_rules! related_issue_fields {
    () => {
        concat!(
            "id identifier title state { ",
            workflow_state_fields!(),
            " }",
        )
    };
}

macro_rules! issue_relation_fields {
    () => {
        concat!(
            "id type issue { ",
            related_issue_fields!(),
            " } relatedIssue { ",
            related_issue_fields!(),
            " }",
        )
    };
}

macro_rules! comment_fields {
    () => {
        concat!(
            "id body user { ",
            user_summary_fields!(),
            " } createdAt updatedAt editedAt url",
        )
    };
}

macro_rules! cycle_fields {
    () => {
        concat!(
            "id name number startsAt endsAt isActive isNext isPast progress",
            " team { ",
            team_summary_fields!(),
            " } completedAt",
        )
    };
}

macro_rules! label_fields {
    () => {
        "id name color description isGroup createdAt"
    };
}

macro_rules! project_status_fields {
    () => {
        "id name color type"
    };
}

macro_rules! project_fields {
    () => {
        concat!(
            "id name description icon color status { ",
            project_status_fields!(),
            " } priority priorityLabel progress",
            " lead { ",
            user_summary_fields!(),
            " } startDate targetDate url createdAt updatedAt",
        )
    };
}

macro_rules! team_fields {
    () => {
        "id name key description color icon private \
         cyclesEnabled issueEstimationType createdAt updatedAt"
    };
}

macro_rules! template_fields {
    () => {
        concat!(
            "id type name description templateData",
            " team { ",
            team_summary_fields!(),
            " } creator { ",
            user_summary_fields!(),
            " } createdAt updatedAt",
        )
    };
}

macro_rules! user_fields {
    () => {
        "id name displayName email active admin"
    };
}
