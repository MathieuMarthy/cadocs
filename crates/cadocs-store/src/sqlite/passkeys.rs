use sqlx::{Row, SqliteConnection};

use super::accounts::{INSERT_SESSION, check_basis};
use super::{BEGIN_WRITE, SqliteStore};
use crate::{
    NewPasskey, NewSession, Passkey, PasskeyKey, PasskeyStore, StoreError, UpdateBasis,
    UsedChallenge,
};

/// Records the challenge, and forgets those expired. One stored already is a `WrongCode`.
async fn use_challenge(
    tx: &mut SqliteConnection,
    challenge: &UsedChallenge<'_>,
    now: i64,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM passkey_challenges WHERE expires_at <= ?1")
        .bind(now)
        .execute(&mut *tx)
        .await?;
    let stored = sqlx::query(
        "INSERT INTO passkey_challenges (challenge, expires_at) VALUES (?1, ?2)
         ON CONFLICT DO NOTHING",
    )
    .bind(challenge.challenge)
    .bind(challenge.expires_at)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if stored == 1 {
        Ok(())
    } else {
        Err(StoreError::WrongCode)
    }
}

fn not_found_unless(changed: u64) -> Result<(), StoreError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(StoreError::PasskeyNotFound)
    }
}

impl PasskeyStore for SqliteStore {
    async fn add_passkey(
        &self,
        passkey: &NewPasskey,
        basis: &UpdateBasis<'_>,
        challenge: &UsedChallenge<'_>,
    ) -> Result<(), StoreError> {
        let mut tx = self.writer.begin_with(BEGIN_WRITE).await?;
        check_basis(&mut tx, &passkey.user_id, basis).await?;
        use_challenge(&mut tx, challenge, passkey.now).await?;
        let stored = sqlx::query(
            "INSERT INTO passkeys (id, user_id, name, public_key, algorithm, sign_count, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING",
        )
        .bind(&passkey.id)
        .bind(&passkey.user_id)
        .bind(&passkey.name)
        .bind(&passkey.public_key)
        .bind(passkey.algorithm)
        .bind(passkey.sign_count)
        .bind(passkey.now)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if stored == 0 {
            return Err(StoreError::PasskeyTaken);
        }
        tx.commit().await?;
        Ok(())
    }

    async fn passkeys(&self, user_id: &str) -> Result<Vec<Passkey>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, name, created_at, last_used_at FROM passkeys WHERE user_id = ?1
             ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(&self.reader)
        .await?;
        Ok(rows
            .iter()
            .map(|row| Passkey {
                id: row.get("id"),
                name: row.get("name"),
                created_at: row.get("created_at"),
                last_used_at: row.get("last_used_at"),
            })
            .collect())
    }

    async fn rename_passkey(&self, user_id: &str, id: &[u8], name: &str) -> Result<(), StoreError> {
        let changed = sqlx::query("UPDATE passkeys SET name = ?3 WHERE id = ?1 AND user_id = ?2")
            .bind(id)
            .bind(user_id)
            .bind(name)
            .execute(&self.writer)
            .await?
            .rows_affected();
        not_found_unless(changed)
    }

    async fn delete_passkey(&self, user_id: &str, id: &[u8]) -> Result<(), StoreError> {
        let changed = sqlx::query("DELETE FROM passkeys WHERE id = ?1 AND user_id = ?2")
            .bind(id)
            .bind(user_id)
            .execute(&self.writer)
            .await?
            .rows_affected();
        not_found_unless(changed)
    }

    async fn passkey_key(&self, id: &[u8]) -> Result<Option<PasskeyKey>, StoreError> {
        let row = sqlx::query(
            "SELECT user_id, public_key, algorithm, sign_count FROM passkeys WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(&self.reader)
        .await?;
        Ok(row.map(|row| PasskeyKey {
            user_id: row.get("user_id"),
            public_key: row.get("public_key"),
            algorithm: row.get("algorithm"),
            sign_count: row.get("sign_count"),
        }))
    }

    async fn create_session_with_passkey(
        &self,
        session: &NewSession,
        id: &[u8],
        sign_count: i64,
        challenge: &UsedChallenge<'_>,
    ) -> Result<bool, StoreError> {
        let mut tx = self.writer.begin_with(BEGIN_WRITE).await?;
        use_challenge(&mut tx, challenge, session.now).await?;
        let counted = sqlx::query(
            "UPDATE passkeys SET sign_count = ?3, last_used_at = ?4
             WHERE id = ?1 AND user_id = ?2 AND (sign_count < ?3 OR (sign_count = 0 AND ?3 = 0))
               AND EXISTS (SELECT 1 FROM users WHERE id = ?2 AND disabled_at IS NULL)",
        )
        .bind(id)
        .bind(&session.user_id)
        .bind(sign_count)
        .bind(session.now)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if counted == 0 {
            return Ok(false);
        }
        sqlx::query(INSERT_SESSION)
            .bind(&session.token_hash)
            .bind(&session.user_id)
            .bind(session.now)
            .bind(session.expires_at)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }
}
