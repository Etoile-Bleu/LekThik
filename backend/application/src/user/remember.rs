use std::sync::Arc;

use domain::{RememberTokenRepo, RememberTokenRepoError, Rotation};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const REMEMBER_TTL_SECONDS: i64 = 30 * 24 * 3600;
pub const REMEMBER_ROTATION_GRACE_SECONDS: i64 = 30;

const TOKEN_LENGTH: usize = 64;

fn generate_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn hash_token(token: &str) -> String {
    Sha256::digest(format!("remember:{token}").as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn is_well_formed(token: &str) -> bool {
    token.len() == TOKEN_LENGTH && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub struct RememberUser {
    repo: Arc<dyn RememberTokenRepo>,
}

impl RememberUser {
    pub fn new(repo: Arc<dyn RememberTokenRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, user_id: Uuid) -> Result<String, RememberTokenRepoError> {
        let token = generate_token();
        self.repo
            .store(user_id, &hash_token(&token), REMEMBER_TTL_SECONDS)
            .await?;
        Ok(token)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedeemedSession {
    pub user_id: Uuid,
    pub replacement_token: Option<String>,
}

pub struct RedeemRememberToken {
    repo: Arc<dyn RememberTokenRepo>,
}

impl RedeemRememberToken {
    pub fn new(repo: Arc<dyn RememberTokenRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(
        &self,
        token: &str,
    ) -> Result<Option<RedeemedSession>, RememberTokenRepoError> {
        if !is_well_formed(token) {
            return Ok(None);
        }

        let replacement = generate_token();
        let rotation = self
            .repo
            .rotate(
                &hash_token(token),
                &hash_token(&replacement),
                REMEMBER_TTL_SECONDS,
                REMEMBER_ROTATION_GRACE_SECONDS,
            )
            .await?;

        Ok(match rotation {
            Rotation::Rotated { user_id } => Some(RedeemedSession {
                user_id,
                replacement_token: Some(replacement),
            }),
            Rotation::AlreadyRotated { user_id } => Some(RedeemedSession {
                user_id,
                replacement_token: None,
            }),
            Rotation::Refused => None,
        })
    }
}

pub struct ForgetRememberToken {
    repo: Arc<dyn RememberTokenRepo>,
}

impl ForgetRememberToken {
    pub fn new(repo: Arc<dyn RememberTokenRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, token: &str) -> Result<(), RememberTokenRepoError> {
        if !is_well_formed(token) {
            return Ok(());
        }
        self.repo.revoke(&hash_token(token)).await
    }
}

pub struct ForgetAllRememberedSessions {
    repo: Arc<dyn RememberTokenRepo>,
}

impl ForgetAllRememberedSessions {
    pub fn new(repo: Arc<dyn RememberTokenRepo>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, email: &str) -> Result<(), RememberTokenRepoError> {
        self.repo.revoke_all_for_email(email).await
    }
}

#[cfg(test)]
mod tests {
    use domain::MockRememberTokenRepo;
    use mockall::predicate::eq;

    use super::*;

    #[tokio::test]
    async fn remembering_stores_only_the_hash_for_thirty_days() {
        let user_id = Uuid::new_v4();
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_store()
            .withf(move |id, hash, ttl| {
                *id == user_id && hash.len() == 64 && *ttl == REMEMBER_TTL_SECONDS
            })
            .times(1)
            .returning(|_, _, _| Ok(()));

        let token = RememberUser::new(Arc::new(repo))
            .execute(user_id)
            .await
            .expect("remembering should succeed");

        assert!(is_well_formed(&token));
    }

    #[tokio::test]
    async fn the_stored_hash_is_not_the_token() {
        let stored = Arc::new(std::sync::Mutex::new(String::new()));
        let seen = stored.clone();
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_store().returning(move |_, hash, _| {
            if let Ok(mut slot) = seen.lock() {
                *slot = hash.to_string();
            }
            Ok(())
        });

        let token = RememberUser::new(Arc::new(repo))
            .execute(Uuid::new_v4())
            .await
            .expect("remembering should succeed");

        let hash = stored.lock().expect("lock").clone();
        assert_ne!(hash, token);
        assert_eq!(hash, hash_token(&token));
    }

    #[tokio::test]
    async fn redeeming_rotates_and_hands_back_a_new_token() {
        let user_id = Uuid::new_v4();
        let token = generate_token();
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_rotate()
            .withf({
                let expected = hash_token(&token);
                move |old, new, ttl, grace| {
                    old == expected
                        && new != expected
                        && *ttl == REMEMBER_TTL_SECONDS
                        && *grace == REMEMBER_ROTATION_GRACE_SECONDS
                }
            })
            .times(1)
            .returning(move |_, _, _, _| Ok(Rotation::Rotated { user_id }));

        let redeemed = RedeemRememberToken::new(Arc::new(repo))
            .execute(&token)
            .await
            .expect("redeeming should succeed")
            .expect("a live token should redeem");

        assert_eq!(redeemed.user_id, user_id);
        let replacement = redeemed.replacement_token.expect("a fresh token");
        assert!(is_well_formed(&replacement));
        assert_ne!(replacement, token);
    }

    #[tokio::test]
    async fn a_token_rotated_a_moment_ago_still_signs_in_without_a_new_token() {
        let user_id = Uuid::new_v4();
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_rotate()
            .returning(move |_, _, _, _| Ok(Rotation::AlreadyRotated { user_id }));

        let redeemed = RedeemRememberToken::new(Arc::new(repo))
            .execute(&generate_token())
            .await
            .expect("redeeming should succeed")
            .expect("a token within the grace should redeem");

        assert_eq!(redeemed.user_id, user_id);
        assert!(redeemed.replacement_token.is_none());
    }

    #[tokio::test]
    async fn a_refused_token_signs_no_one_in() {
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_rotate()
            .returning(|_, _, _, _| Ok(Rotation::Refused));

        let redeemed = RedeemRememberToken::new(Arc::new(repo))
            .execute(&generate_token())
            .await
            .expect("redeeming should succeed");

        assert!(redeemed.is_none());
    }

    #[tokio::test]
    async fn a_malformed_token_never_reaches_the_repository() {
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_rotate().times(0);
        repo.expect_revoke().times(0);
        let repo: Arc<dyn RememberTokenRepo> = Arc::new(repo);

        for token in ["", "short", &"z".repeat(64), &"a".repeat(65)] {
            let redeemed = RedeemRememberToken::new(repo.clone())
                .execute(token)
                .await
                .expect("redeeming should succeed");
            assert!(redeemed.is_none());
            ForgetRememberToken::new(repo.clone())
                .execute(token)
                .await
                .expect("forgetting should succeed");
        }
    }

    #[tokio::test]
    async fn forgetting_revokes_the_hash_of_the_token() {
        let token = generate_token();
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_revoke()
            .with(eq(hash_token(&token)))
            .times(1)
            .returning(|_| Ok(()));

        ForgetRememberToken::new(Arc::new(repo))
            .execute(&token)
            .await
            .expect("forgetting should succeed");
    }

    #[tokio::test]
    async fn forgetting_every_session_of_an_email() {
        let mut repo = MockRememberTokenRepo::new();
        repo.expect_revoke_all_for_email()
            .with(eq("marie@example.com"))
            .times(1)
            .returning(|_| Ok(()));

        ForgetAllRememberedSessions::new(Arc::new(repo))
            .execute("marie@example.com")
            .await
            .expect("forgetting should succeed");
    }
}
