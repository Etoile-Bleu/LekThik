use application::{REMEMBER_TTL_SECONDS, RedeemRememberToken};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::state::{AppState, REMEMBER_COOKIE, SESSION_COOKIE};

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .map(str::trim)
        .find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name && !value.is_empty()).then(|| value.to_string())
        })
}

pub fn session_cookie(token: &str) -> String {
    format!("{SESSION_COOKIE}={token}; HttpOnly; Secure; SameSite=Lax; Path=/")
}

pub fn remember_cookie(token: &str) -> String {
    format!(
        "{REMEMBER_COOKIE}={token}; HttpOnly; Secure; SameSite=Lax; Path=/api; Max-Age={REMEMBER_TTL_SECONDS}"
    )
}

pub fn cleared_remember_cookie() -> String {
    format!("{REMEMBER_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/api; Max-Age=0")
}

pub fn append_cookie(response: &mut Response, cookie: &str) {
    if let Ok(value) = HeaderValue::from_str(cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
}

fn skips_restore(path: &str) -> bool {
    path.ends_with("/auth/login") || path.ends_with("/auth/logout")
}

fn has_live_session(state: &AppState, headers: &HeaderMap) -> bool {
    cookie_value(headers, SESSION_COOKIE)
        .is_some_and(|token| state.token_issuer.verify(&token).is_ok())
}

fn with_session_cookie(request: &mut Request, session_token: &str) {
    let existing = request
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .map(str::trim)
        .filter(|pair| !pair.is_empty() && !pair.starts_with(&format!("{SESSION_COOKIE}=")))
        .collect::<Vec<_>>()
        .join("; ");
    let combined = if existing.is_empty() {
        format!("{SESSION_COOKIE}={session_token}")
    } else {
        format!("{existing}; {SESSION_COOKIE}={session_token}")
    };

    if let Ok(value) = HeaderValue::from_str(&combined) {
        let headers = request.headers_mut();
        headers.remove(header::COOKIE);
        headers.insert(header::COOKIE, value);
    }
}

pub async fn restore_remembered_session(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    if skips_restore(request.uri().path()) || has_live_session(&state, request.headers()) {
        return next.run(request).await;
    }

    let Some(remember_token) = cookie_value(request.headers(), REMEMBER_COOKIE) else {
        return next.run(request).await;
    };

    let redeemed = RedeemRememberToken::new(state.remember_token_repo.clone())
        .execute(&remember_token)
        .await;

    let session = match redeemed {
        Ok(Some(redeemed)) => match state.token_issuer.issue(redeemed.user_id) {
            Ok(session_token) => Some((session_token, redeemed.replacement_token)),
            Err(error) => {
                eprintln!("issuing a remembered session failed: {error}");
                None
            }
        },
        Ok(None) => {
            let mut response = next.run(request).await;
            append_cookie(&mut response, &cleared_remember_cookie());
            return response;
        }
        Err(error) => {
            eprintln!("redeeming a remember token failed: {error}");
            None
        }
    };

    let Some((session_token, replacement)) = session else {
        return next.run(request).await;
    };

    with_session_cookie(&mut request, &session_token);
    let mut response = next.run(request).await;
    append_cookie(&mut response, &session_cookie(&session_token));
    if let Some(replacement) = replacement {
        append_cookie(&mut response, &remember_cookie(&replacement));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_named_cookie_among_several() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; remember=abc; session=xyz"),
        );

        assert_eq!(cookie_value(&headers, "remember").as_deref(), Some("abc"));
        assert_eq!(cookie_value(&headers, "session").as_deref(), Some("xyz"));
        assert_eq!(cookie_value(&headers, "missing"), None);
    }

    #[test]
    fn an_empty_cookie_counts_as_missing() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_static("remember="));

        assert_eq!(cookie_value(&headers, "remember"), None);
    }

    #[test]
    fn the_remember_cookie_is_secure_scoped_to_the_api_and_lasts_thirty_days() {
        let cookie = remember_cookie("abc");

        for part in [
            "HttpOnly",
            "Secure",
            "SameSite=Lax",
            "Path=/api",
            "Max-Age=2592000",
        ] {
            assert!(cookie.contains(part), "{cookie} lacks {part}");
        }
    }

    #[test]
    fn login_and_logout_never_restore_a_session() {
        assert!(skips_restore("/auth/login"));
        assert!(skips_restore("/api/auth/logout"));
        assert!(!skips_restore("/users/me"));
    }
}
