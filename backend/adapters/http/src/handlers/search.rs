use application::SearchCards;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::auth::AuthUser;
use crate::boards_error::boards_error_response;
use crate::dto::{ErrorResponseDto, SearchHitDto};
use crate::state::AppState;

#[derive(Deserialize, IntoParams)]
pub struct SearchParams {
    #[param(min_length = 2, max_length = 100, example = "login")]
    q: Option<String>,
}

#[utoipa::path(
    get,
    path = "/search",
    tag = "cards",
    summary = "Search cards across your workspaces",
    description = "Cards whose title, description or comments contain the text, in every workspace the signed in user belongs to. Title matches come first, then description, then comments, at most 20 cards. The text is 2 to 100 characters and is matched literally, case insensitive.",
    params(SearchParams),
    responses(
        (status = 200, body = Vec<SearchHitDto>),
        (status = 400, description = "Missing, too short, too long or with control characters", body = ErrorResponseDto),
        (status = 401, body = ErrorResponseDto),
    )
)]
pub async fn search_cards(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Query(params): Query<SearchParams>,
) -> Response {
    let use_case = SearchCards::new(state.search_repo.clone());

    match use_case
        .execute(user_id, params.q.as_deref().unwrap_or_default())
        .await
    {
        Ok(hits) => (
            StatusCode::OK,
            Json(hits.into_iter().map(SearchHitDto::from).collect::<Vec<_>>()),
        )
            .into_response(),
        Err(error) => boards_error_response(error),
    }
}
