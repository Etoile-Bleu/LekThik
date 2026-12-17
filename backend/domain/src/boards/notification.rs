use async_trait::async_trait;
use uuid::Uuid;

use super::comment::Person;
use super::error::BoardsError;

pub const MAX_MENTIONS_PER_COMMENT: usize = 10;
pub const NOTIFICATIONS_LIMIT: i64 = 50;
pub const EXCERPT_CHARS: usize = 140;
const USERNAME_MAX_CHARS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Mention,
}

impl NotificationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mention => "mention",
        }
    }

    pub fn parse(value: &str) -> Result<Self, BoardsError> {
        match value {
            "mention" => Ok(Self::Mention),
            _ => Err(BoardsError::Repository(format!(
                "unknown notification kind {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: Uuid,
    pub kind: NotificationKind,
    pub actor: Option<Person>,
    pub card_id: Uuid,
    pub card_title: String,
    pub board_id: Uuid,
    pub board_name: String,
    pub excerpt: String,
    pub created_at: String,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationInbox {
    pub items: Vec<Notification>,
    pub unread: i64,
}

fn is_name_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '.' | '-')
}
pub fn mentioned_usernames(body: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();

    for (index, part) in body.split("```").enumerate() {
        if index % 2 == 1 {
            continue;
        }
        let characters: Vec<char> = part.chars().collect();
        for (at, character) in characters.iter().enumerate() {
            if *character != '@' {
                continue;
            }
            let starts_a_word =
                at == 0 || characters[at - 1].is_whitespace() || characters[at - 1] == '(';
            if !starts_a_word {
                continue;
            }
            let name: String = characters[at + 1..]
                .iter()
                .copied()
                .take_while(|c| is_name_char(*c))
                .take(USERNAME_MAX_CHARS)
                .collect();
            let name = name.trim_end_matches(['.', '-']).to_lowercase();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
            if names.len() == MAX_MENTIONS_PER_COMMENT {
                return names;
            }
        }
    }

    names
}
pub fn excerpt_of(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= EXCERPT_CHARS {
        return flat;
    }
    let cut: String = flat.chars().take(EXCERPT_CHARS).collect();
    format!("{}…", cut.trim_end())
}

#[cfg_attr(feature = "test-utils", mockall::automock)]
#[async_trait]
pub trait NotificationRepo: Send + Sync {
    async fn record_mentions(
        &self,
        author_id: Uuid,
        comment_id: Uuid,
        usernames: Vec<String>,
    ) -> Result<Vec<Uuid>, BoardsError>;
    async fn inbox(&self, user_id: Uuid) -> Result<NotificationInbox, BoardsError>;
    async fn mark_read(&self, user_id: Uuid, notification_id: Uuid) -> Result<(), BoardsError>;
    async fn mark_all_read(&self, user_id: Uuid) -> Result<(), BoardsError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_at_the_start_after_spaces_and_in_brackets() {
        let found = mentioned_usernames("@Marie can you look? cc (@jean) and\n@paul-2");

        assert_eq!(found, vec!["marie", "jean", "paul-2"]);
    }

    #[test]
    fn ignores_emails_and_code() {
        let found = mentioned_usernames(
            "write to marie@example.com\n```\n@secret\n```\nand `@nope` no, but @real yes",
        );

        assert_eq!(found, vec!["real"]);
    }

    #[test]
    fn drops_trailing_punctuation_and_repeats() {
        let found = mentioned_usernames("@marie. @MARIE, @marie- thanks @jean.");

        assert_eq!(found, vec!["marie", "jean"]);
    }

    #[test]
    fn a_lone_at_sign_names_nobody() {
        assert!(mentioned_usernames("meet @ noon, @").is_empty());
    }

    #[test]
    fn keeps_at_most_ten_names() {
        let body: String = (0..30).map(|n| format!("@user{n} ")).collect();

        assert_eq!(mentioned_usernames(&body).len(), MAX_MENTIONS_PER_COMMENT);
    }

    #[test]
    fn an_excerpt_is_one_short_line() {
        assert_eq!(excerpt_of("a\n\n  b\tc"), "a b c");

        let long = excerpt_of(&"mot ".repeat(100));
        assert!(long.chars().count() <= EXCERPT_CHARS + 1);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn the_kind_round_trips_through_its_name() {
        assert_eq!(
            NotificationKind::parse(NotificationKind::Mention.as_str()),
            Ok(NotificationKind::Mention)
        );
        assert!(NotificationKind::parse("poke").is_err());
    }
}
