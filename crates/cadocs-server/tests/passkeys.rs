//! Passkeys (WebAuthn, ADR 0032), signed by a software authenticator.

mod common;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cadocs_store::{AccountStore, NewPasswordReset, now_ms};
use common::{Api, Login, ORIGIN, PASSWORD, Reply, logged_in};
use ring::digest::{SHA256, digest};
use ring::rand::SystemRandom;
use ring::signature::{
    ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256, RsaKeyPair,
};
use serde_json::{Value, json};

const RP_ID: &str = "wiki.example.org";
const ES256: i64 = -7;
const RS256: i64 = -257;
const UP: u8 = 0x01;
const UV: u8 = 0x04;
const AT: u8 = 0x40;

enum Key {
    Ec(EcdsaKeyPair),
    Rsa(RsaKeyPair),
}

/// A software authenticator holding one credential.
struct Authenticator {
    key: Key,
    id: Vec<u8>,
    count: u32,
    flags: u8,
    rp_id: String,
    origin: String,
}

fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match content.len() {
        len if len < 0x80 => out.push(len as u8),
        len if len < 0x100 => out.extend([0x81, len as u8]),
        len => out.extend([0x82, (len >> 8) as u8, len as u8]),
    }
    out.extend_from_slice(content);
    out
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

impl Authenticator {
    fn es256(id: &[u8]) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        Self::with(Key::Ec(key), id)
    }

    fn rs256(id: &[u8]) -> Self {
        let key = RsaKeyPair::from_pkcs8(include_bytes!("oidc-key.der")).unwrap();
        Self::with(Key::Rsa(key), id)
    }

    fn with(key: Key, id: &[u8]) -> Self {
        Self {
            key,
            id: id.to_vec(),
            count: 0,
            flags: UP | UV,
            rp_id: RP_ID.to_owned(),
            origin: ORIGIN.to_owned(),
        }
    }

    fn algorithm(&self) -> i64 {
        match self.key {
            Key::Ec(_) => ES256,
            Key::Rsa(_) => RS256,
        }
    }

    /// The key as `getPublicKey()` gives it: DER `SubjectPublicKeyInfo`.
    fn spki(&self) -> Vec<u8> {
        let (algorithm, key) = match &self.key {
            Key::Ec(key) => {
                let ec = hex("06072a8648ce3d0201");
                let p256 = hex("06082a8648ce3d030107");
                ([ec, p256].concat(), key.public_key().as_ref().to_vec())
            }
            Key::Rsa(key) => {
                let rsa = hex("06092a864886f70d0101010500");
                (rsa, key.public().as_ref().to_vec())
            }
        };
        let bits = [&[0][..], &key].concat();
        der(0x30, &[der(0x30, &algorithm), der(0x03, &bits)].concat())
    }

    fn auth_data(&self, attested: bool) -> Vec<u8> {
        let mut data = digest(&SHA256, self.rp_id.as_bytes()).as_ref().to_vec();
        data.push(self.flags | if attested { AT } else { 0 });
        data.extend(self.count.to_be_bytes());
        if attested {
            data.extend([0; 16]);
            data.extend((self.id.len() as u16).to_be_bytes());
            data.extend(&self.id);
            // The COSE key, which the server never reads.
            data.extend([0xa1, 0x01, 0x02]);
        }
        data
    }

    fn client_data(&self, kind: &str, challenge: &str) -> Vec<u8> {
        json!({ "type": kind, "challenge": challenge, "origin": self.origin, "crossOrigin": false })
            .to_string()
            .into_bytes()
    }

    /// What the browser sends to register the credential.
    fn attestation(&self, challenge: &str) -> Value {
        json!({
            "client_data_json": b64(&self.client_data("webauthn.create", challenge)),
            "authenticator_data": b64(&self.auth_data(true)),
            "public_key": b64(&self.spki()),
            "algorithm": self.algorithm(),
        })
    }

    /// What the browser sends to log in, its counter moved on by `step`.
    fn assertion(&mut self, challenge: &str, step: u32) -> Value {
        self.count += step;
        let client_data = self.client_data("webauthn.get", challenge);
        let auth_data = self.auth_data(false);
        let signed = [&auth_data[..], digest(&SHA256, &client_data).as_ref()].concat();
        let rng = SystemRandom::new();
        let signature = match &self.key {
            Key::Ec(key) => key.sign(&rng, &signed).unwrap().as_ref().to_vec(),
            Key::Rsa(key) => {
                let mut signature = vec![0; key.public().modulus_len()];
                key.sign(&RSA_PKCS1_SHA256, &rng, &signed, &mut signature)
                    .unwrap();
                signature
            }
        };
        json!({
            "id": b64(&self.id),
            "client_data_json": b64(&client_data),
            "authenticator_data": b64(&auth_data),
            "signature": b64(&signature),
        })
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

impl Api {
    async fn registration_challenge(&self, by: &Login) -> String {
        let reply = self.get(by, "/me/passkeys/challenge").await;
        assert_eq!(reply.status, 200, "{reply:?}");
        assert_eq!(reply.body["rp_id"], RP_ID, "{reply:?}");
        reply.body["challenge"].as_str().unwrap().to_owned()
    }

    async fn login_challenge(&self) -> String {
        let reply = self.raw("GET", "/auth/passkey/challenge", &[], b"").await;
        assert_eq!(reply.status, 200, "{reply:?}");
        assert_eq!(reply.body["rp_id"], RP_ID, "{reply:?}");
        reply.body["challenge"].as_str().unwrap().to_owned()
    }

    async fn add_passkey(&self, by: &Login, mut body: Value) -> Reply {
        if body.get("current_password").is_none() {
            body["current_password"] = json!(PASSWORD);
        }
        if body.get("name").is_none() {
            body["name"] = json!("Laptop");
        }
        self.send("POST", "/me/passkeys", &by.headers(), body).await
    }

    async fn passkey_login(&self, body: Value) -> Reply {
        self.send("POST", "/auth/passkey", &[], body).await
    }
}

/// Registers the authenticator's credential for `by`.
async fn registered(api: &Api, by: &Login, key: &Authenticator) {
    let challenge = api.registration_challenge(by).await;
    let reply = api.add_passkey(by, key.attestation(&challenge)).await;
    assert_eq!(reply.status, 201, "{reply:?}");
    assert_eq!(reply.body["id"], b64(&key.id), "{reply:?}");
}

fn logs_in(reply: &Reply) {
    assert_eq!(reply.status, 200, "{reply:?}");
    assert_eq!(reply.body["user"]["email"], "ada@example.org", "{reply:?}");
    assert!(reply.header("set-cookie").is_some(), "{reply:?}");
}

fn refused(reply: &Reply, field: &str) {
    assert!(matches!(reply.status, 400 | 401), "{reply:?}");
    assert_eq!(reply.body["error"]["fields"][field], "wrong", "{reply:?}");
    assert!(reply.header("set-cookie").is_none(), "{reply:?}");
}

#[tokio::test]
async fn an_es256_passkey_logs_in_with_no_address() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred-ec");
    registered(&api, &ada, &key).await;

    let challenge = api.login_challenge().await;
    let reply = api.passkey_login(key.assertion(&challenge, 1)).await;
    logs_in(&reply);
    let login = Login::from(&reply);
    assert_eq!(api.session(&login).await.status, 200);

    let list = api.get(&ada, "/me/passkeys").await;
    assert_eq!(list.status, 200, "{list:?}");
    let passkeys = list.body["passkeys"].as_array().unwrap();
    assert_eq!(passkeys.len(), 1, "{list:?}");
    assert_eq!(passkeys[0]["name"], "Laptop");
    assert!(passkeys[0]["last_used_at"].is_i64(), "{list:?}");
}

#[tokio::test]
async fn an_rs256_passkey_logs_in() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::rs256(b"cred-rsa");
    registered(&api, &ada, &key).await;
    let challenge = api.login_challenge().await;
    logs_in(&api.passkey_login(key.assertion(&challenge, 1)).await);
}

#[tokio::test]
async fn a_passkey_stands_for_the_authenticator_app() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    api.sql(
        "INSERT INTO user_totp (user_id, secret, enabled_at, created_at)
         SELECT id, x'00', 1, 1 FROM users",
    )
    .await;
    let challenge = api.login_challenge().await;
    logs_in(&api.passkey_login(key.assertion(&challenge, 1)).await);
}

#[tokio::test]
async fn a_wrong_origin_is_refused() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    key.origin = "https://evil.example.org".to_owned();
    let challenge = api.registration_challenge(&ada).await;
    refused(
        &api.add_passkey(&ada, key.attestation(&challenge)).await,
        "origin",
    );

    key.origin = ORIGIN.to_owned();
    registered(&api, &ada, &key).await;
    key.origin = "https://wiki.example.org:8443".to_owned();
    let challenge = api.login_challenge().await;
    refused(
        &api.passkey_login(key.assertion(&challenge, 1)).await,
        "origin",
    );
}

#[tokio::test]
async fn another_relying_party_is_refused() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    key.rp_id = "example.org".to_owned();
    let challenge = api.login_challenge().await;
    refused(
        &api.passkey_login(key.assertion(&challenge, 1)).await,
        "authenticator_data",
    );
}

#[tokio::test]
async fn a_wrong_challenge_is_refused() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;

    // One made by the browser, one changed by a byte, and one for a registration.
    let made_up = b64(&[7; 40]);
    refused(
        &api.passkey_login(key.assertion(&made_up, 1)).await,
        "challenge",
    );
    let mut bytes = URL_SAFE_NO_PAD.decode(api.login_challenge().await).unwrap();
    bytes[0] ^= 1;
    refused(
        &api.passkey_login(key.assertion(&b64(&bytes), 1)).await,
        "challenge",
    );
    let registration = api.registration_challenge(&ada).await;
    refused(
        &api.passkey_login(key.assertion(&registration, 1)).await,
        "challenge",
    );

    // And a login challenge for a registration.
    let other = Authenticator::es256(b"other");
    let login = api.login_challenge().await;
    refused(
        &api.add_passkey(&ada, other.attestation(&login)).await,
        "challenge",
    );
}

#[tokio::test]
async fn a_challenge_serves_once() {
    let (api, ada) = logged_in().await;
    // A synced passkey: its counter stays 0, so only the challenge stops a replay.
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let challenge = api.login_challenge().await;
    let assertion = key.assertion(&challenge, 0);
    logs_in(&api.passkey_login(assertion.clone()).await);
    refused(&api.passkey_login(assertion).await, "challenge");

    let used = api.registration_challenge(&ada).await;
    let other = Authenticator::es256(b"other");
    let reply = api.add_passkey(&ada, other.attestation(&used)).await;
    assert_eq!(reply.status, 201, "{reply:?}");
    let third = Authenticator::es256(b"third");
    refused(
        &api.add_passkey(&ada, third.attestation(&used)).await,
        "challenge",
    );
}

#[tokio::test]
async fn a_removed_passkey_no_longer_logs_in() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let path = format!("/me/passkeys/{}", b64(&key.id));
    let reply = api.send("DELETE", &path, &ada.headers(), json!({})).await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let reply = api.send("DELETE", &path, &ada.headers(), json!({})).await;
    assert_eq!(reply.status, 404, "{reply:?}");

    let challenge = api.login_challenge().await;
    let reply = api.passkey_login(key.assertion(&challenge, 1)).await;
    assert_eq!(reply.status, 401, "{reply:?}");
    assert!(reply.header("set-cookie").is_none(), "{reply:?}");
}

#[tokio::test]
async fn a_counter_that_goes_back_is_refused() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let challenge = api.login_challenge().await;
    logs_in(&api.passkey_login(key.assertion(&challenge, 5)).await);
    key.count = 3;
    let challenge = api.login_challenge().await;
    refused(
        &api.passkey_login(key.assertion(&challenge, 0)).await,
        "authenticator_data",
    );
}

#[tokio::test]
async fn user_verification_is_required() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    key.flags = UP;
    let challenge = api.registration_challenge(&ada).await;
    refused(
        &api.add_passkey(&ada, key.attestation(&challenge)).await,
        "authenticator_data",
    );

    key.flags = UP | UV;
    registered(&api, &ada, &key).await;
    key.flags = UP;
    let challenge = api.login_challenge().await;
    refused(
        &api.passkey_login(key.assertion(&challenge, 1)).await,
        "authenticator_data",
    );
}

#[tokio::test]
async fn a_signature_by_another_key_is_refused() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let mut impostor = Authenticator::es256(b"cred");
    let challenge = api.login_challenge().await;
    refused(
        &api.passkey_login(impostor.assertion(&challenge, 1)).await,
        "signature",
    );
}

#[tokio::test]
async fn registering_needs_the_password() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    let challenge = api.registration_challenge(&ada).await;
    let mut body = key.attestation(&challenge);
    body["name"] = json!("Laptop");
    body["current_password"] = Value::Null;
    let reply = api
        .send("POST", "/me/passkeys", &ada.headers(), body.clone())
        .await;
    assert_eq!(reply.status, 400, "{reply:?}");
    assert_eq!(
        reply.body["error"]["fields"]["current_password"],
        "required"
    );
    body["current_password"] = json!("not the password");
    let reply = api.send("POST", "/me/passkeys", &ada.headers(), body).await;
    assert_eq!(reply.body["error"]["fields"]["current_password"], "wrong");
    assert_eq!(api.number("SELECT count(*) FROM passkeys").await, 0);
}

#[tokio::test]
async fn an_account_with_no_password_needs_a_fresh_session() {
    let (api, ada) = logged_in().await;
    api.sql("UPDATE users SET password_hash = NULL").await;
    let key = Authenticator::es256(b"cred");
    let challenge = api.registration_challenge(&ada).await;
    let mut body = key.attestation(&challenge);
    body["current_password"] = Value::Null;
    body["name"] = json!("Laptop");
    let reply = api
        .send("POST", "/me/passkeys", &ada.headers(), body.clone())
        .await;
    assert_eq!(reply.status, 201, "{reply:?}");

    api.sql("UPDATE sessions SET created_at = created_at - 11 * 60 * 1000")
        .await;
    let other = Authenticator::es256(b"other");
    let challenge = api.registration_challenge(&ada).await;
    let mut body = other.attestation(&challenge);
    body["current_password"] = Value::Null;
    body["name"] = json!("Phone");
    let reply = api.send("POST", "/me/passkeys", &ada.headers(), body).await;
    assert_eq!(
        reply.body["error"]["fields"]["session"], "too_old",
        "{reply:?}"
    );
}

#[tokio::test]
async fn a_credential_is_registered_once() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let challenge = api.registration_challenge(&ada).await;
    let reply = api.add_passkey(&ada, key.attestation(&challenge)).await;
    assert_eq!(reply.status, 409, "{reply:?}");
}

#[tokio::test]
async fn an_unknown_algorithm_is_refused() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    let challenge = api.registration_challenge(&ada).await;
    let mut body = key.attestation(&challenge);
    body["algorithm"] = json!(-8);
    let reply = api.add_passkey(&ada, body).await;
    assert_eq!(
        reply.body["error"]["fields"]["algorithm"], "unsupported",
        "{reply:?}"
    );
    // A key of the other algorithm than the one named.
    let mut body = key.attestation(&challenge);
    body["algorithm"] = json!(RS256);
    refused(&api.add_passkey(&ada, body).await, "public_key");
}

#[tokio::test]
async fn passkeys_are_renamed_and_removed_by_their_owner_only() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let path = format!("/me/passkeys/{}", b64(&key.id));
    let bob = api.add_and_login("bob", "bob@example.org").await;
    let rename = json!({ "name": "Stolen" });
    let reply = api.send("PATCH", &path, &bob.headers(), rename).await;
    assert_eq!(reply.status, 404, "{reply:?}");
    let reply = api.send("DELETE", &path, &bob.headers(), json!({})).await;
    assert_eq!(reply.status, 404, "{reply:?}");
    assert_eq!(
        api.get(&bob, "/me/passkeys").await.body["passkeys"],
        json!([])
    );

    let rename = json!({ "name": "  Work laptop " });
    let reply = api.send("PATCH", &path, &ada.headers(), rename).await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let list = api.get(&ada, "/me/passkeys").await;
    assert_eq!(list.body["passkeys"][0]["name"], "Work laptop", "{list:?}");
    let reply = api
        .send("PATCH", &path, &ada.headers(), json!({ "name": " " }))
        .await;
    assert_eq!(
        reply.body["error"]["fields"]["name"], "required",
        "{reply:?}"
    );
}

#[tokio::test]
async fn a_disabled_account_cannot_log_in_with_a_passkey() {
    let (api, ada) = logged_in().await;
    let mut key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    api.sql("UPDATE users SET disabled_at = 1").await;
    let challenge = api.login_challenge().await;
    let reply = api.passkey_login(key.assertion(&challenge, 1)).await;
    assert_eq!(reply.status, 401, "{reply:?}");
}

#[tokio::test]
async fn a_password_reset_removes_the_passkeys() {
    let (api, ada) = logged_in().await;
    let key = Authenticator::es256(b"cred");
    registered(&api, &ada, &key).await;
    let user_id = api.get(&ada, "/session").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let now = now_ms();
    let reset = NewPasswordReset {
        token_hash: "reset".to_owned(),
        user_id,
        created_by: None,
        now,
        expires_at: now + 60_000,
    };
    api.store.create_password_reset(&reset).await.unwrap();
    assert!(
        api.store
            .use_password_reset("reset", "hash", now)
            .await
            .unwrap()
    );
    assert_eq!(api.number("SELECT count(*) FROM passkeys").await, 0);
}

#[tokio::test]
async fn passkey_logins_share_the_limit_of_password_guesses() {
    let (api, _ada) = logged_in().await;
    for _ in 0..10 {
        api.login("ada@example.org", "wrong password").await;
    }
    let mut key = Authenticator::es256(b"cred");
    let challenge = api.login_challenge().await;
    let reply = api.passkey_login(key.assertion(&challenge, 1)).await;
    assert_eq!(reply.status, 429, "{reply:?}");
}
