use std::net::SocketAddr;
use std::sync::Arc;

use adapters_db::{
    PgAccountRepo, PgBlockImageRepo, PgBoardRepo, PgCardRepo, PgCommentRepo, PgFieldRepo,
    PgInvitationRepo, PgLabelRepo, PgListRepo, PgLocator, PgMemberRepo, PgNotificationRepo,
    PgPollRepo, PgPreferencesRepo, PgRememberTokenRepo, PgSearchRepo, PgUserRepo,
    PgVerificationCodeRepo, PgWorkspaceRepo,
};
use adapters_image::ImageCrateSanitizer;
use adapters_mail::{MailSender, SmtpMailer};
use secrecy::SecretString;
use server::events::{Change, EventHub};
use server::jwt::JwtTokenIssuer;
use server::presence::PresenceHub;
use server::state::AppState;
use server::{db, router};

fn required_env(name: &str) -> anyhow::Result<String> {
    std::env::var(name).map_err(|_| anyhow::anyhow!("{name} is not set"))
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let pool = db::connect().await?;
    println!("connected to postgres");

    let jwt_secret = SecretString::from(required_env("JWT_SECRET")?);

    let mailer = SmtpMailer::new(
        &env_or("SMTP_RELAY", "smtp-relay.brevo.com"),
        required_env("SMTP_USERNAME")?,
        SecretString::from(required_env("SMTP_PASSWORD")?),
        MailSender {
            name: env_or("MAIL_FROM_NAME", "LekThik"),
            email: required_env("MAIL_FROM_EMAIL")?,
        },
    )
    .map_err(|error| anyhow::anyhow!("invalid mailer configuration: {error}"))?;

    let state = AppState {
        user_repo: Arc::new(PgUserRepo::new(pool.clone())),
        verification_code_repo: Arc::new(PgVerificationCodeRepo::new(pool.clone())),
        mailer: Arc::new(mailer),
        token_issuer: Arc::new(JwtTokenIssuer::new(jwt_secret)),
        remember_token_repo: Arc::new(PgRememberTokenRepo::new(pool.clone())),
        workspace_repo: Arc::new(PgWorkspaceRepo::new(pool.clone())),
        board_repo: Arc::new(PgBoardRepo::new(pool.clone())),
        list_repo: Arc::new(PgListRepo::new(pool.clone())),
        block_image_repo: Arc::new(PgBlockImageRepo::new(pool.clone())),
        image_sanitizer: Arc::new(ImageCrateSanitizer::new()),
        card_repo: Arc::new(PgCardRepo::new(pool.clone())),
        comment_repo: Arc::new(PgCommentRepo::new(pool.clone())),
        notification_repo: Arc::new(PgNotificationRepo::new(pool.clone())),
        search_repo: Arc::new(PgSearchRepo::new(pool.clone())),
        field_repo: Arc::new(PgFieldRepo::new(pool.clone())),
        poll_repo: Arc::new(PgPollRepo::new(pool.clone())),
        account_repo: Arc::new(PgAccountRepo::new(pool.clone())),
        label_repo: Arc::new(PgLabelRepo::new(pool.clone())),
        member_repo: Arc::new(PgMemberRepo::new(pool.clone())),
        preferences_repo: Arc::new(PgPreferencesRepo::new(pool.clone())),
        invitation_repo: Arc::new(PgInvitationRepo::new(pool.clone())),
        locator: Arc::new(PgLocator::new(pool)),
        events: EventHub::new(),
        presence: Arc::new(PresenceHub::new()),
        app_base_url: env_or("APP_BASE_URL", "http://localhost:5173"),
    };

    // People who stopped reporting leave the board's crowd by themselves, and the board is told.
    let presence = state.presence.clone();
    let events = state.events.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            tick.tick().await;
            for item in presence.sweep(std::time::Instant::now()) {
                events.publish(
                    Change::Presence {
                        workspace_id: item.workspace_id,
                        board_id: item.board_id,
                    },
                    None,
                );
            }
        }
    });

    let app = router::build(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
