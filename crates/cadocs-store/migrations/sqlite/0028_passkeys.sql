-- WebAuthn credentials (ADR 0032). `id` is the credential id the authenticator chose.
CREATE TABLE passkeys (
    id           BLOB PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    public_key   BLOB NOT NULL,       -- DER SubjectPublicKeyInfo, as getPublicKey() gives it
    algorithm    INTEGER NOT NULL,    -- COSE: -7 (ES256) or -257 (RS256)
    sign_count   INTEGER NOT NULL,
    created_at   BIGINT NOT NULL,
    last_used_at BIGINT
);
CREATE INDEX passkeys_user ON passkeys(user_id);

-- Challenges that served, kept until they expire so none serves twice.
CREATE TABLE passkey_challenges (
    challenge  BLOB PRIMARY KEY,
    expires_at BIGINT NOT NULL
);
CREATE INDEX passkey_challenges_expiry ON passkey_challenges(expires_at);
