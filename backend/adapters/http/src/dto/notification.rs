use domain::boards::{Notification, NotificationInbox};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::comment::PersonDto;

#[derive(Serialize, ToSchema)]
pub struct NotificationDto {
    pub id: Uuid,
    #[schema(example = "mention")]
    pub kind: String,
    pub actor: Option<PersonDto>,
    pub card_id: Uuid,
    pub card_title: String,
    pub board_id: Uuid,
    pub board_name: String,
    pub excerpt: String,
    pub created_at: String,
    pub read: bool,
}

impl From<Notification> for NotificationDto {
    fn from(notification: Notification) -> Self {
        Self {
            id: notification.id,
            kind: notification.kind.as_str().to_string(),
            actor: notification.actor.map(Into::into),
            card_id: notification.card_id,
            card_title: notification.card_title,
            board_id: notification.board_id,
            board_name: notification.board_name,
            excerpt: notification.excerpt,
            created_at: notification.created_at,
            read: notification.read,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct NotificationInboxDto {
    pub items: Vec<NotificationDto>,
    pub unread: i64,
}

impl From<NotificationInbox> for NotificationInboxDto {
    fn from(inbox: NotificationInbox) -> Self {
        Self {
            items: inbox.items.into_iter().map(Into::into).collect(),
            unread: inbox.unread,
        }
    }
}
