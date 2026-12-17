use std::sync::Arc;

use domain::boards::{BoardsError, NotificationInbox, NotificationRepo, mentioned_usernames};
use uuid::Uuid;

pub struct NotifyMentions {
    repo: Arc<dyn NotificationRepo>,
}

impl NotifyMentions {
    pub fn new(repo: Arc<dyn NotificationRepo>) -> Self {
        Self { repo }
    }
    pub async fn execute(
        &self,
        author_id: Uuid,
        comment_id: Uuid,
        body: &str,
    ) -> Result<Vec<Uuid>, BoardsError> {
        let names = mentioned_usernames(body);
        if names.is_empty() {
            return Ok(Vec::new());
        }
        self.repo
            .record_mentions(author_id, comment_id, names)
            .await
    }
}

pub struct ListNotifications {
    repo: Arc<dyn NotificationRepo>,
}

impl ListNotifications {
    pub fn new(repo: Arc<dyn NotificationRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, user_id: Uuid) -> Result<NotificationInbox, BoardsError> {
        self.repo.inbox(user_id).await
    }
}

pub struct MarkNotificationRead {
    repo: Arc<dyn NotificationRepo>,
}

impl MarkNotificationRead {
    pub fn new(repo: Arc<dyn NotificationRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, user_id: Uuid, notification_id: Uuid) -> Result<(), BoardsError> {
        self.repo.mark_read(user_id, notification_id).await
    }
}

pub struct MarkAllNotificationsRead {
    repo: Arc<dyn NotificationRepo>,
}

impl MarkAllNotificationsRead {
    pub fn new(repo: Arc<dyn NotificationRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, user_id: Uuid) -> Result<(), BoardsError> {
        self.repo.mark_all_read(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use domain::boards::MockNotificationRepo;

    use super::*;

    #[tokio::test]
    async fn a_comment_without_names_never_asks_storage() {
        let notified = NotifyMentions::new(Arc::new(MockNotificationRepo::new()))
            .execute(Uuid::new_v4(), Uuid::new_v4(), "nothing to see, a@b.c")
            .await
            .expect("notified");

        assert!(notified.is_empty());
    }

    #[tokio::test]
    async fn names_are_lowercased_before_they_reach_storage() {
        let (author, comment, friend) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let mut repo = MockNotificationRepo::new();
        repo.expect_record_mentions()
            .times(1)
            .withf(move |a, c, names| {
                (*a, *c) == (author, comment) && names == &vec!["marie".to_string()]
            })
            .returning(move |_, _, _| Ok(vec![friend]));

        let notified = NotifyMentions::new(Arc::new(repo))
            .execute(author, comment, "Hi @Marie")
            .await
            .expect("notified");

        assert_eq!(notified, vec![friend]);
    }
}
