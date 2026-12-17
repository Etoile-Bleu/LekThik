use async_trait::async_trait;
use domain::boards::{
    BoardsError, NOTIFICATIONS_LIMIT, Notification, NotificationInbox, NotificationKind,
    NotificationRepo, Person, excerpt_of,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::scope::repository_error;

pub struct PgNotificationRepo {
    pool: PgPool,
}

impl PgNotificationRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn notification_from_row(row: &PgRow) -> Result<Notification, BoardsError> {
    let kind: String = row.try_get("kind").map_err(repository_error)?;
    let actor_id: Option<Uuid> = row.try_get("actor_id").map_err(repository_error)?;
    let actor_name: Option<String> = row.try_get("actor_name").map_err(repository_error)?;
    let body: String = row.try_get("body").map_err(repository_error)?;

    Ok(Notification {
        id: row.try_get("id").map_err(repository_error)?,
        kind: NotificationKind::parse(&kind)?,
        actor: match (actor_id, actor_name) {
            (Some(id), Some(username)) => Some(Person { id, username }),
            _ => None,
        },
        card_id: row.try_get("card_id").map_err(repository_error)?,
        card_title: row.try_get("card_title").map_err(repository_error)?,
        board_id: row.try_get("board_id").map_err(repository_error)?,
        board_name: row.try_get("board_name").map_err(repository_error)?,
        excerpt: excerpt_of(&body),
        created_at: row.try_get("created_at").map_err(repository_error)?,
        read: row.try_get("read").map_err(repository_error)?,
    })
}

macro_rules! visible {
    () => {
        "FROM notifications n JOIN cards c ON c.id = n.card_id \
            JOIN lists l ON l.id = c.list_id JOIN boards b ON b.id = l.board_id \
            JOIN workspaces w ON w.id = b.workspace_id \
            JOIN card_comments cc ON cc.id = n.comment_id \
            LEFT JOIN users u ON u.id = n.actor_id \
            WHERE n.user_id = $1 AND EXISTS (SELECT 1 FROM workspace_members m \
                WHERE m.workspace_id = w.id AND m.user_id = $1)"
    };
}

#[async_trait]
impl NotificationRepo for PgNotificationRepo {
    async fn record_mentions(
        &self,
        author_id: Uuid,
        comment_id: Uuid,
        usernames: Vec<String>,
    ) -> Result<Vec<Uuid>, BoardsError> {
        let rows = sqlx::query(concat!(
            "INSERT INTO notifications (user_id, actor_id, card_id, comment_id, kind) \
                SELECT target.id, $1, cc.card_id, cc.id, 'mention' \
                FROM card_comments cc JOIN cards c ON c.id = cc.card_id \
                JOIN lists l ON l.id = c.list_id JOIN boards b ON b.id = l.board_id \
                JOIN workspaces w ON w.id = b.workspace_id \
                JOIN users target ON lower(target.username) = ANY($3) \
                WHERE cc.id = $2 AND cc.author_id = $1 AND target.id <> $1 AND ",
            member_of!("target.id"),
            " ON CONFLICT (user_id, comment_id) DO NOTHING RETURNING user_id"
        ))
        .bind(author_id)
        .bind(comment_id)
        .bind(&usernames)
        .fetch_all(&self.pool)
        .await
        .map_err(repository_error)?;

        rows.iter()
            .map(|row| row.try_get("user_id").map_err(repository_error))
            .collect()
    }

    async fn inbox(&self, user_id: Uuid) -> Result<NotificationInbox, BoardsError> {
        let rows = sqlx::query(concat!(
            "SELECT n.id, n.kind, n.read_at IS NOT NULL AS read, \
                to_char(n.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') \
                    AS created_at, \
                n.card_id, c.title AS card_title, b.id AS board_id, b.name AS board_name, \
                left(cc.body, 600) AS body, u.id AS actor_id, u.username AS actor_name ",
            visible!(),
            " ORDER BY n.created_at DESC, n.id DESC LIMIT $2"
        ))
        .bind(user_id)
        .bind(NOTIFICATIONS_LIMIT)
        .fetch_all(&self.pool)
        .await
        .map_err(repository_error)?;

        let unread: i64 = sqlx::query_scalar(concat!(
            "SELECT count(*) ",
            visible!(),
            " AND n.read_at IS NULL"
        ))
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(repository_error)?;

        Ok(NotificationInbox {
            items: rows
                .iter()
                .map(notification_from_row)
                .collect::<Result<_, _>>()?,
            unread,
        })
    }

    async fn mark_read(&self, user_id: Uuid, notification_id: Uuid) -> Result<(), BoardsError> {
        let result = sqlx::query(
            "UPDATE notifications SET read_at = COALESCE(read_at, now()) \
                WHERE id = $1 AND user_id = $2",
        )
        .bind(notification_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(repository_error)?;

        if result.rows_affected() == 0 {
            return Err(BoardsError::NotFound);
        }
        Ok(())
    }

    async fn mark_all_read(&self, user_id: Uuid) -> Result<(), BoardsError> {
        sqlx::query(
            "UPDATE notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(repository_error)?;
        Ok(())
    }
}
