use async_trait::async_trait;
use domain::{RememberTokenRepo, RememberTokenRepoError, Rotation};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub struct PgRememberTokenRepo {
    pool: PgPool,
}

impl PgRememberTokenRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn repository_error(error: sqlx::Error) -> RememberTokenRepoError {
    RememberTokenRepoError::Repository(error.to_string())
}

#[async_trait]
impl RememberTokenRepo for PgRememberTokenRepo {
    async fn store(
        &self,
        user_id: Uuid,
        token_hash: &str,
        ttl_seconds: i64,
    ) -> Result<(), RememberTokenRepoError> {
        let mut transaction = self.pool.begin().await.map_err(repository_error)?;

        sqlx::query(
            "DELETE FROM remember_tokens \
                WHERE user_id = $1 \
                AND (expires_at <= now() OR replaced_at < now() - interval '1 day')",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(repository_error)?;

        sqlx::query(
            "INSERT INTO remember_tokens (token_hash, user_id, expires_at) \
                VALUES ($1, $2, now() + make_interval(secs => $3))",
        )
        .bind(token_hash)
        .bind(user_id)
        .bind(ttl_seconds as f64)
        .execute(&mut *transaction)
        .await
        .map_err(repository_error)?;

        transaction.commit().await.map_err(repository_error)
    }

    async fn rotate(
        &self,
        token_hash: &str,
        replacement_hash: &str,
        ttl_seconds: i64,
        grace_seconds: i64,
    ) -> Result<Rotation, RememberTokenRepoError> {
        let mut transaction = self.pool.begin().await.map_err(repository_error)?;

        let row = sqlx::query(
            "SELECT user_id, \
                    expires_at > now() AS is_live, \
                    replaced_at IS NOT NULL AS is_replaced, \
                    replaced_at > now() - make_interval(secs => $2) AS within_grace \
                FROM remember_tokens \
                WHERE token_hash = $1 \
                FOR UPDATE",
        )
        .bind(token_hash)
        .bind(grace_seconds as f64)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(repository_error)?;

        let Some(row) = row else {
            return Ok(Rotation::Refused);
        };

        let user_id: Uuid = row.try_get("user_id").map_err(repository_error)?;
        let is_live: bool = row.try_get("is_live").map_err(repository_error)?;
        let is_replaced: bool = row.try_get("is_replaced").map_err(repository_error)?;
        let within_grace: Option<bool> = row.try_get("within_grace").map_err(repository_error)?;

        if !is_live {
            return Ok(Rotation::Refused);
        }

        if is_replaced {
            if within_grace.unwrap_or(false) {
                return Ok(Rotation::AlreadyRotated { user_id });
            }

            sqlx::query("DELETE FROM remember_tokens WHERE user_id = $1")
                .bind(user_id)
                .execute(&mut *transaction)
                .await
                .map_err(repository_error)?;
            transaction.commit().await.map_err(repository_error)?;
            return Ok(Rotation::Refused);
        }

        sqlx::query("UPDATE remember_tokens SET replaced_at = now() WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&mut *transaction)
            .await
            .map_err(repository_error)?;

        sqlx::query(
            "INSERT INTO remember_tokens (token_hash, user_id, expires_at) \
                VALUES ($1, $2, now() + make_interval(secs => $3))",
        )
        .bind(replacement_hash)
        .bind(user_id)
        .bind(ttl_seconds as f64)
        .execute(&mut *transaction)
        .await
        .map_err(repository_error)?;

        transaction.commit().await.map_err(repository_error)?;
        Ok(Rotation::Rotated { user_id })
    }

    async fn revoke(&self, token_hash: &str) -> Result<(), RememberTokenRepoError> {
        sqlx::query("DELETE FROM remember_tokens WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&self.pool)
            .await
            .map_err(repository_error)?;

        Ok(())
    }

    async fn revoke_all_for_email(&self, email: &str) -> Result<(), RememberTokenRepoError> {
        sqlx::query(
            "DELETE FROM remember_tokens \
                WHERE user_id = (SELECT id FROM users WHERE email = $1)",
        )
        .bind(email)
        .execute(&self.pool)
        .await
        .map_err(repository_error)?;

        Ok(())
    }
}
