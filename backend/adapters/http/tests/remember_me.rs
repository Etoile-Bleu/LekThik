mod common;

use axum::http::StatusCode;
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

use common::{
    cookie_pair, json_post, login_request, login_request_remembering, logout_request,
    mark_email_verified, me_request, register_request, set_cookie_named, set_cookies, spawn_app,
    spawn_app_with_mailer,
};

const PASSWORD: &str = "a-strong-password";

async fn registered_and_verified(
    app: &axum::Router,
    pool: &PgPool,
    email: &str,
) -> anyhow::Result<()> {
    let response = app
        .clone()
        .oneshot(register_request(email, "remember-user", PASSWORD)?)
        .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    mark_email_verified(pool, email).await?;
    Ok(())
}

async fn remembered_login(app: &axum::Router, email: &str) -> anyhow::Result<String> {
    let response = app
        .clone()
        .oneshot(login_request_remembering(email, PASSWORD, json!(true))?)
        .await?;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    set_cookie_named(&response, "remember")
        .and_then(|cookie| cookie_pair(&cookie))
        .ok_or_else(|| anyhow::anyhow!("login should set a remember cookie"))
}

fn rotated_remember(response: &axum::response::Response) -> anyhow::Result<String> {
    set_cookie_named(response, "remember")
        .and_then(|cookie| cookie_pair(&cookie))
        .ok_or_else(|| anyhow::anyhow!("the remember token should rotate"))
}

async fn token_rows(pool: &PgPool) -> anyhow::Result<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM remember_tokens")
        .fetch_one(pool)
        .await?)
}

#[tokio::test]
async fn remember_me_sets_a_thirty_day_cookie_whose_token_is_stored_hashed() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "remember@example.com").await?;

    let response = app
        .clone()
        .oneshot(login_request_remembering(
            "remember@example.com",
            PASSWORD,
            json!(true),
        )?)
        .await?;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let session = set_cookie_named(&response, "session")
        .ok_or_else(|| anyhow::anyhow!("a session cookie"))?;
    assert!(!session.contains("Max-Age"), "{session}");
    let remember = set_cookie_named(&response, "remember")
        .ok_or_else(|| anyhow::anyhow!("a remember cookie"))?;
    for part in [
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Path=/api",
        "Max-Age=2592000",
    ] {
        assert!(remember.contains(part), "{remember} lacks {part}");
    }

    let token = cookie_pair(&remember)
        .and_then(|pair| pair.split_once('=').map(|(_, value)| value.to_string()))
        .ok_or_else(|| anyhow::anyhow!("a token value"))?;
    let stored: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM remember_tokens")
        .fetch_all(&pool)
        .await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].len(), 64);
    assert_ne!(stored[0], token);

    Ok(())
}

#[tokio::test]
async fn without_remember_me_no_remember_cookie_is_set() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "browser@example.com").await?;

    let omitted = app
        .clone()
        .oneshot(login_request("browser@example.com", PASSWORD)?)
        .await?;
    let unchecked = app
        .clone()
        .oneshot(login_request_remembering(
            "browser@example.com",
            PASSWORD,
            json!(false),
        )?)
        .await?;

    for response in [omitted, unchecked] {
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(set_cookie_named(&response, "session").is_some());
        assert!(set_cookie_named(&response, "remember").is_none());
    }
    assert_eq!(token_rows(&pool).await?, 0);

    Ok(())
}

#[tokio::test]
async fn after_a_browser_restart_the_remember_cookie_restores_the_session_and_rotates()
-> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "restart@example.com").await?;
    let remember = remembered_login(&app, "restart@example.com").await?;

    let response = app.clone().oneshot(me_request(Some(&remember))?).await?;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(set_cookie_named(&response, "session").is_some());
    let rotated = rotated_remember(&response)?;
    assert_ne!(rotated, remember);

    let again = app.oneshot(me_request(Some(&rotated))?).await?;
    assert_eq!(again.status(), StatusCode::OK);

    Ok(())
}

#[tokio::test]
async fn a_token_rotated_a_moment_ago_still_signs_in_without_rotating_again() -> anyhow::Result<()>
{
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "grace@example.com").await?;
    let remember = remembered_login(&app, "grace@example.com").await?;
    let first = app.clone().oneshot(me_request(Some(&remember))?).await?;
    assert_eq!(first.status(), StatusCode::OK);

    let racing = app.oneshot(me_request(Some(&remember))?).await?;

    assert_eq!(racing.status(), StatusCode::OK);
    assert!(set_cookie_named(&racing, "session").is_some());
    assert!(set_cookie_named(&racing, "remember").is_none());

    Ok(())
}

#[tokio::test]
async fn reusing_an_old_token_after_the_grace_revokes_every_remembered_session()
-> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "stolen@example.com").await?;
    let remember = remembered_login(&app, "stolen@example.com").await?;
    let first = app.clone().oneshot(me_request(Some(&remember))?).await?;
    let rotated = rotated_remember(&first)?;
    sqlx::query(
        "UPDATE remember_tokens SET replaced_at = now() - interval '1 hour' \
            WHERE replaced_at IS NOT NULL",
    )
    .execute(&pool)
    .await?;

    let replayed = app.clone().oneshot(me_request(Some(&remember))?).await?;
    let legitimate = app.oneshot(me_request(Some(&rotated))?).await?;

    assert_eq!(replayed.status(), StatusCode::UNAUTHORIZED);
    let cleared = set_cookie_named(&replayed, "remember")
        .ok_or_else(|| anyhow::anyhow!("the cookie should be cleared"))?;
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    assert_eq!(legitimate.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(token_rows(&pool).await?, 0);

    Ok(())
}

#[tokio::test]
async fn an_expired_remember_token_signs_no_one_in() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "expired@example.com").await?;
    let remember = remembered_login(&app, "expired@example.com").await?;
    sqlx::query("UPDATE remember_tokens SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await?;

    let response = app.oneshot(me_request(Some(&remember))?).await?;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    Ok(())
}

#[tokio::test]
async fn logout_revokes_the_remember_token_and_clears_both_cookies() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "logout@example.com").await?;
    let login = app
        .clone()
        .oneshot(login_request_remembering(
            "logout@example.com",
            PASSWORD,
            json!(true),
        )?)
        .await?;
    let cookies = set_cookies(&login)
        .iter()
        .filter_map(|cookie| cookie_pair(cookie))
        .collect::<Vec<_>>()
        .join("; ");
    let remember = rotated_remember(&login)?;

    let logout = app.clone().oneshot(logout_request(&cookies)?).await?;

    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    for name in ["session", "remember"] {
        let cleared = set_cookie_named(&logout, name)
            .ok_or_else(|| anyhow::anyhow!("the {name} cookie should be cleared"))?;
        assert!(cleared.contains("Max-Age=0"), "{cleared}");
    }
    assert_eq!(token_rows(&pool).await?, 0);
    let after = app.oneshot(me_request(Some(&remember))?).await?;
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);

    Ok(())
}

#[tokio::test]
async fn a_password_reset_revokes_every_remembered_session() -> anyhow::Result<()> {
    let (app, pool, _container, mailer) = spawn_app_with_mailer().await?;
    registered_and_verified(&app, &pool, "reset@example.com").await?;
    let remember = remembered_login(&app, "reset@example.com").await?;

    app.clone()
        .oneshot(json_post(
            "/api/auth/forgot-password",
            json!({ "email": "reset@example.com" }),
        )?)
        .await?;
    let code = mailer
        .latest_code()
        .ok_or_else(|| anyhow::anyhow!("the email should carry a code"))?;
    let reset = app
        .clone()
        .oneshot(json_post(
            "/api/auth/reset-password",
            json!({
                "email": "reset@example.com",
                "code": code,
                "password": "another-strong-password",
            }),
        )?)
        .await?;
    assert_eq!(reset.status(), StatusCode::NO_CONTENT);

    let after = app.oneshot(me_request(Some(&remember))?).await?;
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(token_rows(&pool).await?, 0);

    Ok(())
}

#[tokio::test]
async fn remember_me_with_a_wrong_password_sets_no_cookie_and_stores_nothing() -> anyhow::Result<()>
{
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "wrong@example.com").await?;

    let response = app
        .oneshot(login_request_remembering(
            "wrong@example.com",
            "not-the-password",
            json!(true),
        )?)
        .await?;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(set_cookies(&response).is_empty());
    assert_eq!(token_rows(&pool).await?, 0);

    Ok(())
}

#[tokio::test]
async fn a_remember_me_that_is_not_a_boolean_is_rejected() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    registered_and_verified(&app, &pool, "typed@example.com").await?;

    let response = app
        .oneshot(login_request_remembering(
            "typed@example.com",
            PASSWORD,
            json!("yes"),
        )?)
        .await?;

    assert!(response.status().is_client_error(), "{}", response.status());
    assert!(set_cookies(&response).is_empty());

    Ok(())
}
