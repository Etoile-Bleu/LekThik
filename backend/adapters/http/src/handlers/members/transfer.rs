use application::TransferOwnership;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::boards_error::boards_error_response;
use crate::dto::{ErrorResponseDto, TransferOwnershipRequestDto};
use crate::events::{Change, client_origin};
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/workspaces/{id}/transfer-ownership",
    tag = "members",
    summary = "Hand the workspace to another member",
    description = "Only the owner can do this. The chosen member, who must already belong to the workspace, becomes the owner and the previous owner becomes an admin, so a workspace always has exactly one owner. The new owner must own fewer than 50 workspaces.",
    params(("id" = Uuid, Path, description = "Workspace id")),
    request_body = TransferOwnershipRequestDto,
    responses(
        (status = 204, description = "Ownership transferred"),
        (status = 400, description = "The caller already owns the workspace", body = ErrorResponseDto),
        (status = 401, body = ErrorResponseDto),
        (status = 403, description = "Only the owner can transfer ownership", body = ErrorResponseDto),
        (status = 404, description = "Not a member of the workspace", body = ErrorResponseDto),
        (status = 409, description = "The new owner owns too many workspaces", body = ErrorResponseDto),
    )
)]
pub async fn transfer_ownership(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<TransferOwnershipRequestDto>,
) -> Response {
    let use_case = TransferOwnership::new(state.member_repo.clone());

    match use_case.execute(user_id, id, payload.user_id).await {
        Ok(()) => {
            let origin = client_origin(&headers);
            for subject in [user_id, payload.user_id] {
                state.events.publish(
                    Change::Members {
                        workspace_id: id,
                        user_id: Some(subject),
                    },
                    origin.clone(),
                );
            }
            state
                .events
                .publish(Change::Workspace { workspace_id: id }, origin);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => boards_error_response(error),
    }
}
