use async_trait::async_trait;
use uuid::Uuid;

use super::error::BoardsError;

pub const SEARCH_MIN_CHARS: usize = 2;
pub const SEARCH_MAX_CHARS: usize = 100;
pub const SEARCH_LIMIT: i64 = 20;
const SNIPPET_RADIUS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery(String);

impl SearchQuery {
    pub fn parse(raw: &str) -> Result<Self, BoardsError> {
        let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let length = text.chars().count();
        if length < SEARCH_MIN_CHARS {
            return Err(BoardsError::Invalid(format!(
                "type at least {SEARCH_MIN_CHARS} characters"
            )));
        }
        if length > SEARCH_MAX_CHARS {
            return Err(BoardsError::Invalid(format!(
                "at most {SEARCH_MAX_CHARS} characters"
            )));
        }
        if text.chars().any(char::is_control) {
            return Err(BoardsError::Invalid(
                "control characters are not allowed".to_string(),
            ));
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn like_pattern(&self) -> String {
        let mut pattern = String::with_capacity(self.0.len() + 2);
        pattern.push('%');
        for character in self.0.chars() {
            if matches!(character, '\\' | '%' | '_') {
                pattern.push('\\');
            }
            pattern.push(character);
        }
        pattern.push('%');
        pattern
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMatch {
    Title,
    Description,
    Comment,
}

impl SearchMatch {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
            Self::Comment => "comment",
        }
    }

    pub fn parse(value: &str) -> Result<Self, BoardsError> {
        match value {
            "title" => Ok(Self::Title),
            "description" => Ok(Self::Description),
            "comment" => Ok(Self::Comment),
            _ => Err(BoardsError::Repository(format!(
                "unknown search match {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub card_id: Uuid,
    pub title: String,
    pub snippet: String,
    pub matched_in: SearchMatch,
    pub list_name: String,
    pub board_id: Uuid,
    pub board_name: String,
    pub workspace_id: Uuid,
    pub workspace_name: String,
}

fn fold(character: char) -> char {
    character.to_lowercase().next().unwrap_or(character)
}

pub fn snippet_around(text: &str, needle: &str) -> String {
    let flat: Vec<char> = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    let folded: Vec<char> = flat.iter().copied().map(fold).collect();
    let wanted: Vec<char> = needle.chars().map(fold).collect();

    let found = if wanted.is_empty() {
        None
    } else {
        folded
            .windows(wanted.len())
            .position(|window| window == wanted.as_slice())
    };
    let start = found.map_or(0, |at| at.saturating_sub(SNIPPET_RADIUS));
    let end = found.map_or(flat.len().min(SNIPPET_RADIUS * 2), |at| {
        (at + wanted.len() + SNIPPET_RADIUS).min(flat.len())
    });

    let body: String = flat[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < flat.len() { "…" } else { "" };
    format!("{before}{body}{after}")
}

#[cfg_attr(feature = "test-utils", mockall::automock)]
#[async_trait]
pub trait SearchRepo: Send + Sync {
    async fn search_cards(
        &self,
        user_id: Uuid,
        query: SearchQuery,
    ) -> Result<Vec<SearchHit>, BoardsError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_trimmed_and_its_spaces_collapsed() {
        let query = SearchQuery::parse("  login \t  bug \n").expect("parse");

        assert_eq!(query.as_str(), "login bug");
    }

    #[test]
    fn a_query_too_short_too_long_or_hidden_is_refused() {
        for bad in ["", " ", "a", " b ", "bell\u{7}x", &"x".repeat(101)] {
            assert!(SearchQuery::parse(bad).is_err(), "{bad:?}");
        }
        assert!(SearchQuery::parse(&"é".repeat(SEARCH_MAX_CHARS)).is_ok());
        assert!(SearchQuery::parse("ab").is_ok());
    }

    #[test]
    fn wildcards_are_matched_as_plain_characters() {
        let query = SearchQuery::parse(r"100%_a\b").expect("parse");

        assert_eq!(query.like_pattern(), r"%100\%\_a\\b%");
    }

    #[test]
    fn a_snippet_is_centred_on_the_match_without_regard_to_case() {
        let text = format!("{} Needle {}", "a ".repeat(60), "b ".repeat(60));

        let snippet = snippet_around(&text, "needle");

        assert!(snippet.contains("Needle"));
        assert!(snippet.starts_with('…') && snippet.ends_with('…'));
        assert!(snippet.chars().count() < 130);
    }

    #[test]
    fn a_short_text_is_shown_whole_and_on_one_line() {
        assert_eq!(
            snippet_around("Fix the\n login  bug", "login"),
            "Fix the login bug"
        );
    }

    #[test]
    fn a_snippet_without_the_needle_shows_the_start() {
        let snippet = snippet_around(&"word ".repeat(60), "absent");

        assert!(snippet.starts_with("word"));
        assert!(snippet.ends_with('…'));
    }

    #[test]
    fn the_kind_of_match_round_trips_through_its_name() {
        for kind in [
            SearchMatch::Title,
            SearchMatch::Description,
            SearchMatch::Comment,
        ] {
            assert_eq!(SearchMatch::parse(kind.as_str()), Ok(kind));
        }
        assert!(SearchMatch::parse("tag").is_err());
    }
}
