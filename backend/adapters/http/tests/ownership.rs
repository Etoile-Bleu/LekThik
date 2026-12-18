mod common;

use axum::http::StatusCode;
use common::{call, create_workspace_board_list, signed_in_cookie, spawn_app};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn join(
    pool: &PgPool,
    workspace_id: &str,
    email: &str,
    role: &str,
) -> anyhow::Result<String> {
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(pool)
        .await?;
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1::uuid, $2, $3)",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(role)
    .execute(pool)
    .await?;
    Ok(id.to_string())
}

async fn transfer(
    app: &axum::Router,
    cookie: &str,
    workspace_id: &str,
    new_owner_id: &str,
) -> anyhow::Result<(StatusCode, Value)> {
    call(
        app,
        "POST",
        &format!("/api/workspaces/{workspace_id}/transfer-ownership"),
        Some(cookie),
        Some(json!({ "user_id": new_owner_id })),
    )
    .await
}

async fn roles(pool: &PgPool, workspace_id: &str) -> anyhow::Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT u.username, m.role FROM workspace_members m JOIN users u ON u.id = m.user_id \
            WHERE m.workspace_id = $1::uuid ORDER BY u.username",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await?)
}

async fn delete_workspace(
    app: &axum::Router,
    cookie: &str,
    workspace_id: &str,
) -> anyhow::Result<StatusCode> {
    let (status, _) = call(
        app,
        "DELETE",
        &format!("/api/workspaces/{workspace_id}"),
        Some(cookie),
        None,
    )
    .await?;
    Ok(status)
}

#[tokio::test]
async fn the_owner_hands_the_workspace_over_and_becomes_an_admin() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;
    let wen_id = join(&pool, &workspace_id, "wen@example.com", "writer").await?;

    let (status, body) = transfer(&app, &alice, &workspace_id, &wen_id).await?;

    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(
        roles(&pool, &workspace_id).await?,
        vec![
            ("alice".to_string(), "admin".to_string()),
            ("wen".to_string(), "owner".to_string()),
        ]
    );
    assert_eq!(
        delete_workspace(&app, &alice, &workspace_id).await?,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        delete_workspace(&app, &wen, &workspace_id).await?,
        StatusCode::NO_CONTENT
    );
    Ok(())
}

#[tokio::test]
async fn the_previous_owner_can_now_leave_and_the_new_one_cannot() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;
    let wen_id = join(&pool, &workspace_id, "wen@example.com", "admin").await?;
    let alice_id: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'alice@example.com'")
            .fetch_one(&pool)
            .await?;
    transfer(&app, &alice, &workspace_id, &wen_id).await?;

    let (leave_new_owner, _) = call(
        &app,
        "DELETE",
        &format!("/api/workspaces/{workspace_id}/members/{wen_id}"),
        Some(&wen),
        None,
    )
    .await?;
    let (leave_previous_owner, _) = call(
        &app,
        "DELETE",
        &format!("/api/workspaces/{workspace_id}/members/{alice_id}"),
        Some(&alice),
        None,
    )
    .await?;

    assert_eq!(leave_new_owner, StatusCode::CONFLICT);
    assert_eq!(leave_previous_owner, StatusCode::NO_CONTENT);
    Ok(())
}

#[tokio::test]
async fn nobody_but_the_owner_can_transfer_ownership() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let rita = signed_in_cookie(&app, &pool, "rita@example.com", "rita").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;
    let wen_id = join(&pool, &workspace_id, "wen@example.com", "admin").await?;
    let rita_id = join(&pool, &workspace_id, "rita@example.com", "writer").await?;

    let (by_admin, _) = transfer(&app, &wen, &workspace_id, &wen_id).await?;
    let (by_writer, _) = transfer(&app, &rita, &workspace_id, &rita_id).await?;

    assert_eq!(by_admin, StatusCode::FORBIDDEN);
    assert_eq!(by_writer, StatusCode::FORBIDDEN);
    assert_eq!(
        roles(&pool, &workspace_id).await?,
        vec![
            ("alice".to_string(), "owner".to_string()),
            ("rita".to_string(), "writer".to_string()),
            ("wen".to_string(), "admin".to_string()),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn the_new_owner_must_be_another_member_of_the_workspace() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let eve = signed_in_cookie(&app, &pool, "eve@example.com", "eve").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;
    let alice_id: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'alice@example.com'")
            .fetch_one(&pool)
            .await?;
    let eve_id: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'eve@example.com'")
            .fetch_one(&pool)
            .await?;

    let (to_self, _) = transfer(&app, &alice, &workspace_id, &alice_id.to_string()).await?;
    let (to_stranger, _) = transfer(&app, &alice, &workspace_id, &eve_id.to_string()).await?;
    let (to_nobody, _) = transfer(
        &app,
        &alice,
        &workspace_id,
        &uuid::Uuid::new_v4().to_string(),
    )
    .await?;
    let (by_outsider, _) = transfer(&app, &eve, &workspace_id, &eve_id.to_string()).await?;

    assert_eq!(to_self, StatusCode::BAD_REQUEST);
    assert_eq!(to_stranger, StatusCode::NOT_FOUND);
    assert_eq!(to_nobody, StatusCode::NOT_FOUND);
    assert_eq!(by_outsider, StatusCode::NOT_FOUND);
    assert_eq!(
        roles(&pool, &workspace_id).await?,
        vec![("alice".to_string(), "owner".to_string())]
    );
    Ok(())
}

#[tokio::test]
async fn a_body_that_is_not_an_id_is_refused_and_a_session_is_required() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;

    let (malformed, _) = call(
        &app,
        "POST",
        &format!("/api/workspaces/{workspace_id}/transfer-ownership"),
        Some(&alice),
        Some(json!({ "user_id": "not-an-id" })),
    )
    .await?;
    let (anonymous, _) =
        transfer(&app, "", &workspace_id, &uuid::Uuid::new_v4().to_string()).await?;

    assert!(malformed.is_client_error(), "{malformed}");
    assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn two_transfers_at_once_leave_exactly_one_owner() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    signed_in_cookie(&app, &pool, "rita@example.com", "rita").await?;
    let (workspace_id, _, _) = create_workspace_board_list(&app, &alice).await?;
    let wen_id = join(&pool, &workspace_id, "wen@example.com", "writer").await?;
    let rita_id = join(&pool, &workspace_id, "rita@example.com", "writer").await?;

    let (first, second) = tokio::join!(
        transfer(&app, &alice, &workspace_id, &wen_id),
        transfer(&app, &alice, &workspace_id, &rita_id)
    );
    let statuses = [first?.0, second?.0];

    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::NO_CONTENT)
            .count(),
        1,
        "{statuses:?}"
    );
    let owners: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM workspace_members WHERE workspace_id = $1::uuid AND role = 'owner'",
    )
    .bind(&workspace_id)
    .fetch_one(&pool)
    .await?;
    assert_eq!(owners, 1);
    Ok(())
}
