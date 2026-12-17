mod common;

use axum::http::StatusCode;
use common::{call, create_workspace_board_list, id_of, signed_in_cookie, spawn_app};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn join(pool: &PgPool, workspace_id: &str, email: &str, role: &str) -> anyhow::Result<()> {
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
    Ok(())
}

async fn new_card(app: &axum::Router, cookie: &str, list_id: &str) -> anyhow::Result<String> {
    let (status, card) = call(
        app,
        "POST",
        &format!("/api/lists/{list_id}/cards"),
        Some(cookie),
        Some(json!({ "title": "Ship it" })),
    )
    .await?;
    anyhow::ensure!(status == StatusCode::CREATED, "card not created");
    id_of(&card)
}

async fn say(app: &axum::Router, cookie: &str, card_id: &str, body: &str) -> anyhow::Result<Value> {
    let (status, posted) = call(
        app,
        "POST",
        &format!("/api/cards/{card_id}/comments"),
        Some(cookie),
        Some(json!({ "body": body })),
    )
    .await?;
    anyhow::ensure!(status == StatusCode::CREATED, "comment: {status} {posted}");
    Ok(posted)
}

async fn inbox(app: &axum::Router, cookie: &str) -> anyhow::Result<Value> {
    let (status, body) = call(app, "GET", "/api/notifications", Some(cookie), None).await?;
    anyhow::ensure!(status == StatusCode::OK, "inbox: {status} {body}");
    Ok(body)
}

#[tokio::test]
async fn a_mention_lands_in_the_inbox_of_the_person_named() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, board_id, list_id) = create_workspace_board_list(&app, &alice).await?;
    join(&pool, &workspace_id, "wen@example.com", "reader").await?;
    let card_id = new_card(&app, &alice, &list_id).await?;

    say(&app, &alice, &card_id, "Hey @Wen,\ncould you review this?").await?;

    let seen = inbox(&app, &wen).await?;
    assert_eq!(seen["unread"], 1);
    let item = &seen["items"][0];
    assert_eq!(item["kind"], "mention");
    assert_eq!(item["actor"]["username"], "alice");
    assert_eq!(item["card_id"], card_id);
    assert_eq!(item["card_title"], "Ship it");
    assert_eq!(item["board_id"], board_id);
    assert_eq!(item["board_name"], "Roadmap");
    assert_eq!(item["excerpt"], "Hey @Wen, could you review this?");
    assert_eq!(item["read"], false);

    assert_eq!(inbox(&app, &alice).await?["unread"], 0);
    Ok(())
}

#[tokio::test]
async fn nobody_is_told_about_themselves_strangers_or_code() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let eve = signed_in_cookie(&app, &pool, "eve@example.com", "eve").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    join(&pool, &workspace_id, "wen@example.com", "writer").await?;
    let card_id = new_card(&app, &alice, &list_id).await?;

    say(
        &app,
        &alice,
        &card_id,
        "@alice note to self, @eve is not here, ```\n@wen\n```",
    )
    .await?;

    assert_eq!(inbox(&app, &alice).await?["unread"], 0);
    assert_eq!(inbox(&app, &eve).await?["unread"], 0);
    assert_eq!(inbox(&app, &wen).await?["unread"], 0);
    Ok(())
}

#[tokio::test]
async fn editing_only_notifies_the_names_added_and_never_twice() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let rita = signed_in_cookie(&app, &pool, "rita@example.com", "rita").await?;
    let (workspace_id, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    join(&pool, &workspace_id, "wen@example.com", "writer").await?;
    join(&pool, &workspace_id, "rita@example.com", "writer").await?;
    let card_id = new_card(&app, &alice, &list_id).await?;
    let posted = say(&app, &alice, &card_id, "@wen look").await?;

    let (status, _) = call(
        &app,
        "PATCH",
        &format!("/api/cards/{card_id}/comments/{}", id_of(&posted)?),
        Some(&alice),
        Some(json!({ "body": "@wen @rita look" })),
    )
    .await?;
    assert_eq!(status, StatusCode::OK);

    assert_eq!(
        inbox(&app, &wen).await?["items"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(inbox(&app, &rita).await?["unread"], 1);
    Ok(())
}

#[tokio::test]
async fn reading_one_or_all_clears_the_count_and_belongs_to_its_owner() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    join(&pool, &workspace_id, "wen@example.com", "writer").await?;
    let card_id = new_card(&app, &alice, &list_id).await?;
    say(&app, &alice, &card_id, "@wen one").await?;
    say(&app, &alice, &card_id, "@wen two").await?;

    let seen = inbox(&app, &wen).await?;
    assert_eq!(seen["unread"], 2);
    let first = id_of(&seen["items"][0])?;

    let (status, _) = call(
        &app,
        "POST",
        &format!("/api/notifications/{first}/read"),
        Some(&alice),
        None,
    )
    .await?;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "somebody else's notification"
    );

    let (status, _) = call(
        &app,
        "POST",
        &format!("/api/notifications/{first}/read"),
        Some(&wen),
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(inbox(&app, &wen).await?["unread"], 1);

    let (status, _) = call(&app, "POST", "/api/notifications/read", Some(&wen), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let after = inbox(&app, &wen).await?;
    assert_eq!(after["unread"], 0);
    assert_eq!(after["items"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[tokio::test]
async fn a_person_who_left_the_workspace_stops_seeing_its_mentions() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let wen = signed_in_cookie(&app, &pool, "wen@example.com", "wen").await?;
    let (workspace_id, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    join(&pool, &workspace_id, "wen@example.com", "writer").await?;
    let card_id = new_card(&app, &alice, &list_id).await?;
    say(&app, &alice, &card_id, "@wen secret plans").await?;
    assert_eq!(inbox(&app, &wen).await?["unread"], 1);

    sqlx::query(
        "DELETE FROM workspace_members WHERE workspace_id = $1::uuid \
            AND user_id = (SELECT id FROM users WHERE email = 'wen@example.com')",
    )
    .bind(&workspace_id)
    .execute(&pool)
    .await?;

    let seen = inbox(&app, &wen).await?;
    assert_eq!(seen["unread"], 0);
    assert_eq!(seen["items"].as_array().map(Vec::len), Some(0));
    Ok(())
}

#[tokio::test]
async fn the_inbox_needs_a_session() -> anyhow::Result<()> {
    let (app, _pool, _container) = spawn_app().await?;

    let (status, _) = call(&app, "GET", "/api/notifications", None, None).await?;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn a_notification_id_that_is_not_an_id_is_refused() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;

    let (status, _) = call(
        &app,
        "POST",
        "/api/notifications/not-an-id/read",
        Some(&alice),
        None,
    )
    .await?;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    Ok(())
}
