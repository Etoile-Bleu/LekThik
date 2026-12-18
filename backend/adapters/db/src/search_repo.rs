use async_trait::async_trait;
use domain::boards::{
    BoardsError, SEARCH_LIMIT, SearchHit, SearchMatch, SearchQuery, SearchRepo, snippet_around,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::scope::repository_error;

pub struct PgSearchRepo {
    pool: PgPool,
}

impl PgSearchRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! hits_where {
    ($rank:literal, $matched:literal, $text:literal, $join:literal, $column:literal) => {
        concat!(
            "SELECT c.id AS card_id, c.title, ",
            $rank,
            " AS rank, '",
            $matched,
            "' AS matched_in, ",
            $text,
            " AS found, l.name AS list_name, b.id AS board_id, b.name AS board_name, \
                w.id AS workspace_id, w.name AS workspace_name \
                FROM ",
            owned_card!(),
            " ",
            $join,
            " WHERE ",
            member_of!("$1"),
            " AND ",
            $column,
            " ILIKE $2"
        )
    };
}

fn hit_from_row(row: &PgRow, needle: &str) -> Result<SearchHit, BoardsError> {
    let matched: String = row.try_get("matched_in").map_err(repository_error)?;
    let found: String = row.try_get("found").map_err(repository_error)?;

    Ok(SearchHit {
        card_id: row.try_get("card_id").map_err(repository_error)?,
        title: row.try_get("title").map_err(repository_error)?,
        snippet: snippet_around(&found, needle),
        matched_in: SearchMatch::parse(&matched)?,
        list_name: row.try_get("list_name").map_err(repository_error)?,
        board_id: row.try_get("board_id").map_err(repository_error)?,
        board_name: row.try_get("board_name").map_err(repository_error)?,
        workspace_id: row.try_get("workspace_id").map_err(repository_error)?,
        workspace_name: row.try_get("workspace_name").map_err(repository_error)?,
    })
}

#[async_trait]
impl SearchRepo for PgSearchRepo {
    async fn search_cards(
        &self,
        user_id: Uuid,
        query: SearchQuery,
    ) -> Result<Vec<SearchHit>, BoardsError> {
        let rows = sqlx::query(concat!(
            "SELECT * FROM (SELECT DISTINCT ON (hit.card_id) hit.* FROM (",
            hits_where!("1", "title", "c.title", "", "c.title"),
            " UNION ALL ",
            hits_where!("2", "description", "c.description", "", "c.description"),
            " UNION ALL ",
            hits_where!(
                "3",
                "comment",
                "cc.body",
                "JOIN card_comments cc ON cc.card_id = c.id",
                "cc.body"
            ),
            ") hit ORDER BY hit.card_id, hit.rank) best ORDER BY best.rank, best.title, best.card_id \
                LIMIT $3"
        ))
        .bind(user_id)
        .bind(query.like_pattern())
        .bind(SEARCH_LIMIT)
        .fetch_all(&self.pool)
        .await
        .map_err(repository_error)?;

        rows.iter()
            .map(|row| hit_from_row(row, query.as_str()))
            .collect()
    }
}
