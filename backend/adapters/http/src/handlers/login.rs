use application::{LoginUser, LoginUserError, RememberUser};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use validator::Validate;

use crate::dto::{ErrorResponseDto, LoginUserRequestDto};
use crate::remember::{append_cookie, remember_cookie, session_cookie};
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "auth",
    summary = "Log in with email and password",
    description = "Verifies the password against the stored argon2 hash and sets a session cookie carrying a short-lived JWT, which ends with the browser. With `remember_me`, it also sets a `remember` cookie (HttpOnly, Secure, SameSite=Lax, thirty days) holding a random token stored only as a hash: when the session is gone, the next API call restores it from that cookie and rotates the token.",
    request_body = LoginUserRequestDto,
    responses(
        (status = 204, description = "Session cookie set"),
        (status = 400, body = ErrorResponseDto),
        (status = 401, body = ErrorResponseDto),
        (status = 403, description = "Password is right but the email is not verified yet", body = ErrorResponseDto),
    )
)]
pub async fn login_user(
    State(state): State<AppState>,
    Json(payload): Json<LoginUserRequestDto>,
) -> Response {
    if let Err(validation_errors) = payload.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponseDto {
                message: validation_errors.to_string(),
            }),
        )
            .into_response();
    }

    let use_case = LoginUser::new(state.user_repo.clone());

    let user = match use_case.execute(&payload.email, &payload.password).await {
        Ok(user) => user,
        Err(error @ LoginUserError::InvalidCredentials) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponseDto {
                    message: error.to_string(),
                }),
            )
                .into_response();
        }
        Err(error @ LoginUserError::EmailNotVerified) => {
            return (
                StatusCode::FORBIDDEN,
                Json(ErrorResponseDto {
                    message: error.to_string(),
                }),
            )
                .into_response();
        }
        Err(error @ LoginUserError::Repository(_)) => {
            eprintln!("login_user failed: {error}");

            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponseDto {
                    message: "internal server error".to_string(),
                }),
            )
                .into_response();
        }
    };

    let token = match state.token_issuer.issue(user.id) {
        Ok(token) => token,
        Err(error) => {
            eprintln!("issuing session token failed: {error}");

            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponseDto {
                    message: "internal server error".to_string(),
                }),
            )
                .into_response();
        }
    };

    let remember_token = if payload.remember_me {
        match RememberUser::new(state.remember_token_repo.clone())
            .execute(user.id)
            .await
        {
            Ok(remember_token) => Some(remember_token),
            Err(error) => {
                eprintln!("remembering the session failed: {error}");

                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponseDto {
                        message: "internal server error".to_string(),
                    }),
                )
                    .into_response();
            }
        }
    } else {
        None
    };

    let mut response = StatusCode::NO_CONTENT.into_response();
    append_cookie(&mut response, &session_cookie(&token));
    if let Some(remember_token) = remember_token {
        append_cookie(&mut response, &remember_cookie(&remember_token));
    }
    response
}
