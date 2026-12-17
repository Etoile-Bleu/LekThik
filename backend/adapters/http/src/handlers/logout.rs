use application::ForgetRememberToken;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::remember::{append_cookie, cleared_remember_cookie, cookie_value};
use crate::state::{AppState, REMEMBER_COOKIE, SESSION_COOKIE};

#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    summary = "Log out",
    description = "Clears the session cookie and the `remember` cookie, and revokes the remembered token server side so it can never restore a session again. The session JWT itself is stateless and short-lived: a copy of it stays valid until it expires.",
    responses((status = 204, description = "Session and remember cookies cleared"))
)]
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(remember_token) = cookie_value(&headers, REMEMBER_COOKIE)
        && let Err(error) = ForgetRememberToken::new(state.remember_token_repo.clone())
            .execute(&remember_token)
            .await
    {
        eprintln!("revoking the remember token failed: {error}");
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    append_cookie(
        &mut response,
        &format!("{SESSION_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0"),
    );
    append_cookie(&mut response, &cleared_remember_cookie());
    response
}
