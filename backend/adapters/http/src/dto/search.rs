use domain::boards::SearchHit;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct SearchHitDto {
    pub card_id: Uuid,
    pub title: String,
    pub snippet: String,
    #[schema(example = "title")]
    pub matched_in: String,
    pub list_name: String,
    pub board_id: Uuid,
    pub board_name: String,
    pub workspace_id: Uuid,
    pub workspace_name: String,
}

impl From<SearchHit> for SearchHitDto {
    fn from(hit: SearchHit) -> Self {
        Self {
            card_id: hit.card_id,
            title: hit.title,
            snippet: hit.snippet,
            matched_in: hit.matched_in.as_str().to_string(),
            list_name: hit.list_name,
            board_id: hit.board_id,
            board_name: hit.board_name,
            workspace_id: hit.workspace_id,
            workspace_name: hit.workspace_name,
        }
    }
}
