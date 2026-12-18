mod common;

use axum::http::StatusCode;
use common::{call, create_workspace_board_list, id_of, signed_in_cookie, spawn_app};
use serde_json::{Value, json};

async fn new_card(
    app: &axum::Router,
    cookie: &str,
    list_id: &str,
    title: &str,
) -> anyhow::Result<String> {
    let (status, card) = call(
        app,
        "POST",
        &format!("/api/lists/{list_id}/cards"),
        Some(cookie),
        Some(json!({ "title": title })),
    )
    .await?;
    anyhow::ensure!(status == StatusCode::CREATED, "card not created");
    id_of(&card)
}

async fn describe(
    app: &axum::Router,
    cookie: &str,
    card_id: &str,
    description: &str,
) -> anyhow::Result<()> {
    let (status, _) = call(
        app,
        "PATCH",
        &format!("/api/cards/{card_id}"),
        Some(cookie),
        Some(json!({ "description": description })),
    )
    .await?;
    anyhow::ensure!(status == StatusCode::OK, "description not saved");
    Ok(())
}

async fn comment(
    app: &axum::Router,
    cookie: &str,
    card_id: &str,
    body: &str,
) -> anyhow::Result<()> {
    let (status, _) = call(
        app,
        "POST",
        &format!("/api/cards/{card_id}/comments"),
        Some(cookie),
        Some(json!({ "body": body })),
    )
    .await?;
    anyhow::ensure!(status == StatusCode::CREATED, "comment not saved");
    Ok(())
}

async fn search(app: &axum::Router, cookie: &str, text: &str) -> anyhow::Result<Vec<Value>> {
    let encoded: String = text
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    let (status, body) = call(
        app,
        "GET",
        &format!("/api/search?q={encoded}"),
        Some(cookie),
        None,
    )
    .await?;
    anyhow::ensure!(status == StatusCode::OK, "search: {status} {body}");
    Ok(body.as_array().cloned().unwrap_or_default())
}

#[tokio::test]
async fn a_card_is_found_by_its_title_description_or_comment_with_the_best_match_first()
-> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let (_, board_id, list_id) = create_workspace_board_list(&app, &alice).await?;
    let in_comment = new_card(&app, &alice, &list_id, "Third").await?;
    let in_description = new_card(&app, &alice, &list_id, "Second").await?;
    let in_title = new_card(&app, &alice, &list_id, "Fix the Login page").await?;
    comment(&app, &alice, &in_comment, "users cannot LOGIN on mobile").await?;
    describe(
        &app,
        &alice,
        &in_description,
        "the login redirect is broken",
    )
    .await?;

    let hits = search(&app, &alice, "login").await?;

    let order: Vec<(&str, &str)> = hits
        .iter()
        .map(|hit| {
            (
                hit["card_id"].as_str().unwrap_or_default(),
                hit["matched_in"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        order,
        vec![
            (in_title.as_str(), "title"),
            (in_description.as_str(), "description"),
            (in_comment.as_str(), "comment"),
        ]
    );
    assert_eq!(hits[0]["board_id"], board_id);
    assert_eq!(hits[0]["board_name"], "Roadmap");
    assert_eq!(hits[0]["workspace_name"], "Team");
    assert_eq!(hits[0]["list_name"], "To do");
    assert!(
        hits[2]["snippet"]
            .as_str()
            .unwrap_or_default()
            .contains("LOGIN")
    );
    Ok(())
}

#[tokio::test]
async fn a_card_matching_in_several_places_is_listed_once() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let (_, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    let card = new_card(&app, &alice, &list_id, "Deploy script").await?;
    describe(&app, &alice, &card, "the deploy runs nightly").await?;
    comment(&app, &alice, &card, "deploy failed twice").await?;

    let hits = search(&app, &alice, "deploy").await?;

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["matched_in"], "title");
    Ok(())
}

#[tokio::test]
async fn strangers_never_find_the_cards_of_a_workspace_they_are_not_in() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let eve = signed_in_cookie(&app, &pool, "eve@example.com", "eve").await?;
    let (_, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    let card = new_card(&app, &alice, &list_id, "Secret merger plan").await?;
    describe(&app, &alice, &card, "secret details").await?;
    comment(&app, &alice, &card, "secret comment").await?;

    assert_eq!(search(&app, &alice, "secret").await?.len(), 1);
    assert!(search(&app, &eve, "secret").await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn wildcards_in_the_query_are_matched_as_plain_characters() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let (_, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    new_card(&app, &alice, &list_id, "Save 50% now").await?;
    new_card(&app, &alice, &list_id, "Save 500 now").await?;
    new_card(&app, &alice, &list_id, "snake_case").await?;
    new_card(&app, &alice, &list_id, "snakeXcase").await?;

    assert_eq!(search(&app, &alice, "50%").await?.len(), 1);
    assert_eq!(search(&app, &alice, "e_c").await?.len(), 1);
    assert!(search(&app, &alice, "%%").await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn at_most_twenty_cards_come_back() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;
    let (_, _, list_id) = create_workspace_board_list(&app, &alice).await?;
    for number in 0..25 {
        new_card(&app, &alice, &list_id, &format!("Task {number}")).await?;
    }

    assert_eq!(search(&app, &alice, "task").await?.len(), 20);
    Ok(())
}

#[tokio::test]
async fn a_missing_short_or_oversized_query_is_refused() -> anyhow::Result<()> {
    let (app, pool, _container) = spawn_app().await?;
    let alice = signed_in_cookie(&app, &pool, "alice@example.com", "alice").await?;

    for uri in [
        "/api/search".to_string(),
        "/api/search?q=".to_string(),
        "/api/search?q=a".to_string(),
        format!("/api/search?q={}", "x".repeat(101)),
        "/api/search?q=bad%07bell".to_string(),
    ] {
        let (status, _) = call(&app, "GET", &uri, Some(&alice), None).await?;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
    }
    Ok(())
}

#[tokio::test]
async fn searching_needs_a_session() -> anyhow::Result<()> {
    let (app, _pool, _container) = spawn_app().await?;

    let (status, _) = call(&app, "GET", "/api/search?q=login", None, None).await?;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}
