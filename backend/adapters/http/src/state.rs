use std::sync::Arc;

use domain::boards::{
    BlockImageRepo, BoardRepo, CardRepo, CommentRepo, FieldRepo, ImageSanitizer, InvitationRepo,
    LabelRepo, ListRepo, Locator, MemberRepo, NotificationRepo, PollRepo, SearchRepo,
    WorkspaceRepo,
};
use domain::{
    Mailer, PreferencesRepo, RememberTokenRepo, TokenIssuer, UserRepo, VerificationCodeRepo,
};

use crate::events::EventHub;
use crate::presence::PresenceHub;

pub const SESSION_COOKIE: &str = "session";
pub const REMEMBER_COOKIE: &str = "remember";

#[derive(Clone)]
pub struct AppState {
    pub user_repo: Arc<dyn UserRepo>,
    pub verification_code_repo: Arc<dyn VerificationCodeRepo>,
    pub mailer: Arc<dyn Mailer>,
    pub token_issuer: Arc<dyn TokenIssuer>,
    pub remember_token_repo: Arc<dyn RememberTokenRepo>,
    pub workspace_repo: Arc<dyn WorkspaceRepo>,
    pub board_repo: Arc<dyn BoardRepo>,
    pub list_repo: Arc<dyn ListRepo>,
    pub block_image_repo: Arc<dyn BlockImageRepo>,
    pub image_sanitizer: Arc<dyn ImageSanitizer>,
    pub card_repo: Arc<dyn CardRepo>,
    pub comment_repo: Arc<dyn CommentRepo>,
    pub notification_repo: Arc<dyn NotificationRepo>,
    pub search_repo: Arc<dyn SearchRepo>,
    pub field_repo: Arc<dyn FieldRepo>,
    pub poll_repo: Arc<dyn PollRepo>,
    pub account_repo: Arc<dyn domain::AccountRepo>,
    pub label_repo: Arc<dyn LabelRepo>,
    pub member_repo: Arc<dyn MemberRepo>,
    pub preferences_repo: Arc<dyn PreferencesRepo>,
    pub invitation_repo: Arc<dyn InvitationRepo>,
    pub locator: Arc<dyn Locator>,
    pub events: EventHub,
    /// Who is looking at which board right now. In memory only, never stored.
    pub presence: Arc<PresenceHub>,
    /// Public address of the web app, used in links sent by email.
    pub app_base_url: String,
}
