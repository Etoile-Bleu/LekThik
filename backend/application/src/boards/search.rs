use std::sync::Arc;

use domain::boards::{BoardsError, SearchHit, SearchQuery, SearchRepo};
use uuid::Uuid;

pub struct SearchCards {
    repo: Arc<dyn SearchRepo>,
}

impl SearchCards {
    pub fn new(repo: Arc<dyn SearchRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, user_id: Uuid, text: &str) -> Result<Vec<SearchHit>, BoardsError> {
        let query = SearchQuery::parse(text)?;
        self.repo.search_cards(user_id, query).await
    }
}

#[cfg(test)]
mod tests {
    use domain::boards::MockSearchRepo;

    use super::*;

    #[tokio::test]
    async fn a_query_that_is_too_short_never_reaches_storage() {
        let hits = SearchCards::new(Arc::new(MockSearchRepo::new()))
            .execute(Uuid::new_v4(), " a ")
            .await;

        assert!(matches!(hits, Err(BoardsError::Invalid(_))));
    }

    #[tokio::test]
    async fn the_cleaned_query_and_the_person_reach_storage() {
        let user = Uuid::new_v4();
        let mut repo = MockSearchRepo::new();
        repo.expect_search_cards()
            .times(1)
            .withf(move |u, query| *u == user && query.as_str() == "login bug")
            .returning(|_, _| Ok(Vec::new()));

        let hits = SearchCards::new(Arc::new(repo))
            .execute(user, "  login   bug ")
            .await
            .expect("hits");

        assert!(hits.is_empty());
    }
}
