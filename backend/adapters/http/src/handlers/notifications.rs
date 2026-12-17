use application::{ListNotifications, MarkAllNotificationsRead, MarkNotificationRead};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::boards_error::boards_error_response;
use crate::dto::{ErrorResponseDto, NotificationInboxDto};
use crate::events::Change;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/notifications",
    tag = "notifications",
    summary = "Your notifications",
    description = "The latest 50 times somebody mentioned you with @ in a card comment, newest first, with how many are unread. Only mentions in workspaces you still belong to are shown.",
    responses(
        (status = 200, body = NotificationInboxDto),
        (status = 401, body = ErrorResponseDto),
    )
)]
pub async fn list_notifications(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Response {
    let use_case = ListNotifications::new(state.notification_repo.clone());

    match use_case.execute(user_id).await {
        Ok(inbox) => (StatusCode::OK, Json(NotificationInboxDto::from(inbox))).into_response(),
        Err(error) => boards_error_response(error),
    }
}

#[utoipa::path(
    post,
    path = "/notifications/read",
    tag = "notifications",
    summary = "Mark every notification as read",
    responses(
        (status = 204, description = "Marked"),
        (status = 401, body = ErrorResponseDto),
    )
)]
pub async fn mark_all_notifications_read(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Response {
    let use_case = MarkAllNotificationsRead::new(state.notification_repo.clone());

    match use_case.execute(user_id).await {
        Ok(()) => {
            state
                .events
                .publish(Change::Notifications { user_id }, None);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => boards_error_response(error),
    }
}

#[utoipa::path(
    post,
    path = "/notifications/{id}/read",
    tag = "notifications",
    summary = "Mark one notification as read",
    params(("id" = Uuid, Path, description = "Notification id")),
    responses(
        (status = 204, description = "Marked"),
        (status = 401, body = ErrorResponseDto),
        (status = 404, description = "Not yours or not found", body = ErrorResponseDto),
    )
)]
pub async fn mark_notification_read(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    let use_case = MarkNotificationRead::new(state.notification_repo.clone());

    match use_case.execute(user_id, id).await {
        Ok(()) => {
            state
                .events
                .publish(Change::Notifications { user_id }, None);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => boards_error_response(error),
    }
}
