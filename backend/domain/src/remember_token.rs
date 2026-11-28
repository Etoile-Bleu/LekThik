use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum RememberTokenRepoError {
    #[error("repository error: {0}")]
    Repository(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    Rotated { user_id: Uuid },
    AlreadyRotated { user_id: Uuid },
    Refused,
}

#[cfg_attr(feature = "test-utils", mockall::automock)]
#[async_trait]
pub trait RememberTokenRepo: Send + Sync {
    async fn store(
        &self,
        user_id: Uuid,
        token_hash: &str,
        ttl_seconds: i64,
    ) -> Result<(), RememberTokenRepoError>;

    async fn rotate(
        &self,
        token_hash: &str,
        replacement_hash: &str,
        ttl_seconds: i64,
        grace_seconds: i64,
    ) -> Result<Rotation, RememberTokenRepoError>;

    async fn revoke(&self, token_hash: &str) -> Result<(), RememberTokenRepoError>;

    async fn revoke_all_for_email(&self, email: &str) -> Result<(), RememberTokenRepoError>;
}

#[async_trait]
impl RememberTokenRepo for Arc<dyn RememberTokenRepo> {
    async fn store(
        &self,
        user_id: Uuid,
        token_hash: &str,
        ttl_seconds: i64,
    ) -> Result<(), RememberTokenRepoError> {
        self.as_ref().store(user_id, token_hash, ttl_seconds).await
    }

    async fn rotate(
        &self,
        token_hash: &str,
        replacement_hash: &str,
        ttl_seconds: i64,
        grace_seconds: i64,
    ) -> Result<Rotation, RememberTokenRepoError> {
        self.as_ref()
            .rotate(token_hash, replacement_hash, ttl_seconds, grace_seconds)
            .await
    }

    async fn revoke(&self, token_hash: &str) -> Result<(), RememberTokenRepoError> {
        self.as_ref().revoke(token_hash).await
    }

    async fn revoke_all_for_email(&self, email: &str) -> Result<(), RememberTokenRepoError> {
        self.as_ref().revoke_all_for_email(email).await
    }
}
