//! The checks of WebAuthn Level 2, sections 7.1 and 7.2, for passkeys (ADR 0032). The browser
//! hands the key out as DER (`getPublicKey()`), so nothing here reads CBOR.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest::{SHA256, digest};
use ring::hmac;
use ring::signature::{
    ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey, VerificationAlgorithm,
};
use serde::Deserialize;
use subtle::ConstantTimeEq;

/// COSE algorithm ids.
pub const ES256: i64 = -7;
pub const RS256: i64 = -257;

/// How long a challenge serves, which covers a login screen left open with the autofill waiting.
pub const CHALLENGE_MS: i64 = 10 * 60 * 1000;
const RANDOM_BYTES: usize = 16;
const MAC_BYTES: usize = 16;
const CHALLENGE_BYTES: usize = RANDOM_BYTES + 8 + MAC_BYTES;

const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;
const ATTESTED: u8 = 0x40;
/// The longest credential id WebAuthn allows.
const MAX_ID_BYTES: usize = 1023;

/// The `AlgorithmIdentifier`s of `SubjectPublicKeyInfo`, as DER.
const EC_P256: &[u8] =
    b"\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07";
const RSA: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00";

/// What failed, named as the field of the request that carried it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    ClientData,
    Origin,
    Challenge,
    AuthenticatorData,
    PublicKey,
    Algorithm,
    Signature,
}

impl Refusal {
    pub fn field(self) -> &'static str {
        match self {
            Self::ClientData => "client_data_json",
            Self::Origin => "origin",
            Self::Challenge => "challenge",
            Self::AuthenticatorData => "authenticator_data",
            Self::PublicKey => "public_key",
            Self::Algorithm => "algorithm",
            Self::Signature => "signature",
        }
    }

    pub fn problem(self) -> &'static str {
        match self {
            Self::Algorithm => "unsupported",
            _ => "wrong",
        }
    }
}

/// What a challenge was handed out for: a login, or a registration by one account.
#[derive(Debug, Clone, Copy)]
pub enum Purpose<'a> {
    Login,
    Register(&'a str),
}

fn mac(key: &[u8; 32], purpose: Purpose<'_>, signed: &[u8]) -> hmac::Tag {
    let mut context = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
    // `code_key` also keys the mailed codes: this label keeps the two apart.
    context.update(b"cadocs passkey challenge\0");
    match purpose {
        Purpose::Login => context.update(b"login\0"),
        Purpose::Register(user_id) => {
            context.update(b"register\0");
            context.update(user_id.as_bytes());
            context.update(b"\0");
        }
    }
    context.update(signed);
    context.sign()
}

/// 16 random bytes, the expiry, and a MAC over both and the purpose: nothing is stored.
pub fn new_challenge(
    key: &[u8; 32],
    purpose: Purpose<'_>,
    now: i64,
) -> Result<Vec<u8>, getrandom::Error> {
    let mut challenge = vec![0; RANDOM_BYTES];
    getrandom::fill(&mut challenge)?;
    challenge.extend((now + CHALLENGE_MS).to_be_bytes());
    let tag = mac(key, purpose, &challenge);
    challenge.extend(&tag.as_ref()[..MAC_BYTES]);
    Ok(challenge)
}

/// Checks a challenge handed out by `new_challenge` for `purpose`, and returns its expiry.
pub fn check_challenge(
    key: &[u8; 32],
    purpose: Purpose<'_>,
    challenge: &[u8],
    now: i64,
) -> Result<i64, Refusal> {
    if challenge.len() != CHALLENGE_BYTES {
        return Err(Refusal::Challenge);
    }
    let (signed, tag) = challenge.split_at(RANDOM_BYTES + 8);
    let expected = mac(key, purpose, signed);
    if !bool::from(expected.as_ref()[..MAC_BYTES].ct_eq(tag)) {
        return Err(Refusal::Challenge);
    }
    let expires_at = i64::from_be_bytes(signed[RANDOM_BYTES..].try_into().expect("8 bytes"));
    if expires_at <= now {
        return Err(Refusal::Challenge);
    }
    Ok(expires_at)
}

#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
    #[serde(default, rename = "crossOrigin")]
    cross_origin: bool,
}

/// Checks `clientDataJSON` for a ceremony of `kind` (`webauthn.create` or `webauthn.get`) from
/// `origin`, and returns the challenge it signs.
pub fn check_client_data(json: &[u8], kind: &str, origin: &str) -> Result<Vec<u8>, Refusal> {
    let data: ClientData = serde_json::from_slice(json).map_err(|_| Refusal::ClientData)?;
    if data.kind != kind {
        return Err(Refusal::ClientData);
    }
    if data.cross_origin || data.origin != origin {
        return Err(Refusal::Origin);
    }
    URL_SAFE_NO_PAD
        .decode(data.challenge)
        .map_err(|_| Refusal::Challenge)
}

/// The fields of authenticator data read here.
#[derive(Debug, PartialEq, Eq)]
pub struct AuthData<'a> {
    pub sign_count: u32,
    /// The credential id, empty unless `attested`.
    pub credential_id: &'a [u8],
}

/// Checks authenticator data for relying party `rp_id`, with the user present and verified.
/// A registration's (`attested`) carries the credential; a login's does not.
pub fn check_auth_data<'a>(
    data: &'a [u8],
    rp_id: &str,
    attested: bool,
) -> Result<AuthData<'a>, Refusal> {
    let refused = Refusal::AuthenticatorData;
    let (rp_hash, rest) = data.split_at_checked(32).ok_or(refused)?;
    let (&flags, rest) = rest.split_first().ok_or(refused)?;
    let (count, rest) = rest.split_at_checked(4).ok_or(refused)?;
    let verified = USER_PRESENT | USER_VERIFIED;
    if rp_hash != digest(&SHA256, rp_id.as_bytes()).as_ref()
        || flags & verified != verified
        || (flags & ATTESTED != 0) != attested
    {
        return Err(refused);
    }
    let sign_count = u32::from_be_bytes(count.try_into().expect("4 bytes"));
    let mut credential_id: &[u8] = &[];
    if attested {
        // The AAGUID, then the id's length and the id. The COSE key after it is not read.
        let (_, rest) = rest.split_at_checked(16).ok_or(refused)?;
        let (length, rest) = rest.split_at_checked(2).ok_or(refused)?;
        let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
        if length == 0 || length > MAX_ID_BYTES {
            return Err(refused);
        }
        credential_id = rest.get(..length).ok_or(refused)?;
    }
    Ok(AuthData {
        sign_count,
        credential_id,
    })
}

/// Whether a login's counter may follow the stored one: it grows, or both stay 0 (synced
/// passkeys never count).
pub fn counter_follows(stored: i64, signed: u32) -> bool {
    let signed = i64::from(signed);
    signed > stored || (signed == 0 && stored == 0)
}

/// One DER element of `tag`: its content, and what follows it.
fn element(input: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (&found, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    if found != tag {
        return None;
    }
    let (length, rest) = match first {
        0..=0x7f => (usize::from(first), rest),
        0x81 | 0x82 => {
            let (bytes, rest) = rest.split_at_checked(usize::from(first & 0x7f))?;
            let length = bytes.iter().fold(0, |sum, &b| sum << 8 | usize::from(b));
            (length, rest)
        }
        _ => return None,
    };
    rest.split_at_checked(length)
}

/// The key inside a `SubjectPublicKeyInfo`, in the form `ring` takes for `algorithm`.
fn key_of(spki: &[u8], algorithm: i64) -> Option<(&'static dyn VerificationAlgorithm, &[u8])> {
    let (info, rest) = element(spki, 0x30)?;
    let (identifier, info) = element(info, 0x30)?;
    let (bits, after) = element(info, 0x03)?;
    let (&0, key) = bits.split_first()? else {
        return None;
    };
    if !rest.is_empty() || !after.is_empty() {
        return None;
    }
    match algorithm {
        // An uncompressed point.
        ES256 if identifier == EC_P256 && key.len() == 65 && key[0] == 4 => {
            Some((&ECDSA_P256_SHA256_ASN1, key))
        }
        // `RSAPublicKey`, as DER.
        RS256 if identifier == RSA => Some((&RSA_PKCS1_2048_8192_SHA256, key)),
        _ => None,
    }
}

/// Checks a key handed out at registration.
pub fn check_key(spki: &[u8], algorithm: i64) -> Result<(), Refusal> {
    if !matches!(algorithm, ES256 | RS256) {
        return Err(Refusal::Algorithm);
    }
    key_of(spki, algorithm)
        .map(|_| ())
        .ok_or(Refusal::PublicKey)
}

/// Checks a login's signature, over the authenticator data and the hash of the client data.
pub fn verify(
    spki: &[u8],
    algorithm: i64,
    auth_data: &[u8],
    client_data: &[u8],
    signature: &[u8],
) -> Result<(), Refusal> {
    let (algorithm, key) = key_of(spki, algorithm).ok_or(Refusal::PublicKey)?;
    let signed = [auth_data, digest(&SHA256, client_data).as_ref()].concat();
    UnparsedPublicKey::new(algorithm, key)
        .verify(&signed, signature)
        .map_err(|_| Refusal::Signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [9; 32];
    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn a_challenge_serves_its_purpose_until_it_expires() {
        let challenge = new_challenge(&KEY, Purpose::Login, NOW).unwrap();
        assert_eq!(challenge.len(), CHALLENGE_BYTES);
        assert_eq!(
            check_challenge(&KEY, Purpose::Login, &challenge, NOW),
            Ok(NOW + CHALLENGE_MS)
        );
        let late = NOW + CHALLENGE_MS;
        assert!(check_challenge(&KEY, Purpose::Login, &challenge, late).is_err());
        assert!(check_challenge(&[1; 32], Purpose::Login, &challenge, NOW).is_err());
        assert!(check_challenge(&KEY, Purpose::Register("u1"), &challenge, NOW).is_err());

        let registration = new_challenge(&KEY, Purpose::Register("u1"), NOW).unwrap();
        assert!(check_challenge(&KEY, Purpose::Register("u1"), &registration, NOW).is_ok());
        assert!(check_challenge(&KEY, Purpose::Register("u2"), &registration, NOW).is_err());
        assert!(check_challenge(&KEY, Purpose::Login, &registration[..39], NOW).is_err());
    }

    #[test]
    fn an_expiry_moved_by_hand_breaks_the_mac() {
        let mut challenge = new_challenge(&KEY, Purpose::Login, NOW).unwrap();
        challenge[RANDOM_BYTES] ^= 0x40;
        assert!(check_challenge(&KEY, Purpose::Login, &challenge, NOW).is_err());
    }

    #[test]
    fn client_data_names_its_ceremony_and_origin() {
        let data = |kind: &str, origin: &str, cross: bool| {
            serde_json::json!({ "type": kind, "challenge": "AAEC", "origin": origin, "crossOrigin": cross })
                .to_string()
        };
        let origin = "https://wiki.example.org";
        let get = data("webauthn.get", origin, false);
        assert_eq!(
            check_client_data(get.as_bytes(), "webauthn.get", origin),
            Ok(vec![0, 1, 2])
        );
        let create = data("webauthn.create", origin, false);
        let wrong = check_client_data(create.as_bytes(), "webauthn.get", origin);
        assert_eq!(wrong, Err(Refusal::ClientData));
        let cross = data("webauthn.get", origin, true);
        let wrong = check_client_data(cross.as_bytes(), "webauthn.get", origin);
        assert_eq!(wrong, Err(Refusal::Origin));
        assert_eq!(
            check_client_data(b"{", "webauthn.get", origin),
            Err(Refusal::ClientData)
        );
    }

    #[test]
    fn short_authenticator_data_is_refused() {
        let mut data = digest(&SHA256, b"wiki.example.org").as_ref().to_vec();
        data.push(USER_PRESENT | USER_VERIFIED | ATTESTED);
        data.extend([0, 0, 0, 7]);
        assert!(check_auth_data(&data, "wiki.example.org", true).is_err());
        data.extend([0; 16]);
        data.extend([0, 3, 1, 2]);
        assert!(check_auth_data(&data, "wiki.example.org", true).is_err());
        data.push(3);
        let read = check_auth_data(&data, "wiki.example.org", true).unwrap();
        assert_eq!(read.sign_count, 7);
        assert_eq!(read.credential_id, [1, 2, 3]);
        assert!(check_auth_data(&data, "wiki.example.org", false).is_err());
    }

    #[test]
    fn a_counter_grows_or_stays_at_zero() {
        assert!(counter_follows(0, 0));
        assert!(counter_follows(0, 1));
        assert!(counter_follows(4, 5));
        assert!(!counter_follows(5, 5));
        assert!(!counter_follows(5, 0));
    }

    #[test]
    fn der_lengths_are_read_in_both_forms() {
        assert_eq!(
            element(b"\x03\x02\x00\x01rest", 0x03),
            Some((&b"\x00\x01"[..], &b"rest"[..]))
        );
        let long = [&[0x30, 0x81, 0x80][..], &[7; 0x80]].concat();
        assert_eq!(element(&long, 0x30).map(|(c, _)| c.len()), Some(0x80));
        assert_eq!(element(b"\x30\x05\x00", 0x30), None);
        assert_eq!(element(b"\x31\x00", 0x30), None);
        assert_eq!(element(b"\x30\x83\x00\x00\x01\x00", 0x30), None);
    }

    #[test]
    fn a_key_must_match_its_algorithm() {
        let point = [&[4][..], &[1; 64]].concat();
        let bits = [&[0][..], &point].concat();
        let spki = |identifier: &[u8]| {
            let inner = [
                &[0x30, identifier.len() as u8][..],
                identifier,
                &[0x03, 66],
                &bits,
            ]
            .concat();
            [&[0x30, inner.len() as u8][..], &inner].concat()
        };
        assert_eq!(check_key(&spki(EC_P256), ES256), Ok(()));
        assert_eq!(check_key(&spki(EC_P256), RS256), Err(Refusal::PublicKey));
        assert_eq!(check_key(&spki(RSA), ES256), Err(Refusal::PublicKey));
        assert_eq!(check_key(&spki(EC_P256), -8), Err(Refusal::Algorithm));
        let trailing = [spki(EC_P256), vec![0]].concat();
        assert_eq!(check_key(&trailing, ES256), Err(Refusal::PublicKey));
    }
}
