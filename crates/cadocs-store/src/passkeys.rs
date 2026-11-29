//! WebAuthn passkeys of an account (ADR 0032). The checks of the signatures live in the server:
//! this stores what they need, and the challenges that served.

use std::future::Future;

use crate::{NewSession, StoreError, UpdateBasis};

#[derive(Debug, Clone)]
pub struct NewPasskey {
    pub id: Vec<u8>,
    pub user_id: String,
    pub name: String,
    pub public_key: Vec<u8>,
    pub algorithm: i64,
    pub sign_count: i64,
    pub now: i64,
}

/// A passkey as its owner sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passkey {
    pub id: Vec<u8>,
    pub name: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

/// What a login checks a signature against.
#[derive(Debug, Clone)]
pub struct PasskeyKey {
    pub user_id: String,
    pub public_key: Vec<u8>,
    pub algorithm: i64,
    pub sign_count: i64,
}

/// A challenge that served, kept until it expires so that it serves once.
#[derive(Debug, Clone, Copy)]
pub struct UsedChallenge<'a> {
    pub challenge: &'a [u8],
    pub expires_at: i64,
}

pub trait PasskeyStore: Send + Sync + 'static {
    /// Stores a passkey and uses its challenge. A challenge used before is a `WrongCode`, a
    /// credential id stored before a `PasskeyTaken`, and a `basis` that no longer holds a
    /// `StaleCredentials`, as for `update_user`.
    fn add_passkey(
        &self,
        passkey: &NewPasskey,
        basis: &UpdateBasis<'_>,
        challenge: &UsedChallenge<'_>,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The passkeys of an account, oldest first.
    fn passkeys(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<Vec<Passkey>, StoreError>> + Send;

    /// Renames a passkey of `user_id`, else `PasskeyNotFound`.
    fn rename_passkey(
        &self,
        user_id: &str,
        id: &[u8],
        name: &str,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Removes a passkey of `user_id`, else `PasskeyNotFound`.
    fn delete_passkey(
        &self,
        user_id: &str,
        id: &[u8],
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The key of a credential, for a login.
    fn passkey_key(
        &self,
        id: &[u8],
    ) -> impl Future<Output = Result<Option<PasskeyKey>, StoreError>> + Send;

    /// Uses the challenge, stores the counter and opens the session, in one transaction.
    /// Returns `false` when the passkey is gone or belongs to another account, the account is
    /// disabled, or the counter did not grow past the stored one (unless both are 0): each may
    /// have changed since `passkey_key`. A challenge used before is a `WrongCode`.
    fn create_session_with_passkey(
        &self,
        session: &NewSession,
        id: &[u8],
        sign_count: i64,
        challenge: &UsedChallenge<'_>,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;
}
