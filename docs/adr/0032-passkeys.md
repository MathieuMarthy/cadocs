# ADR 0032: Passkeys checked by hand with ring, with user verification, standing for both factors

Status: accepted. Builds on ADR 0027 (the authenticator app) and ADR 0028 (OIDC, its hand-written checks).

## Context

Step 77 adds WebAuthn passkeys: registering one from a logged-in account, and logging in with a discoverable credential, with no address typed. A WebAuthn server checks a JSON document from the browser, a binary structure from the authenticator, and a signature. Libraries such as `webauthn-rs` bring `openssl`, a CBOR parser and their own types for a few hundred lines of checks. The default build already links `ring`, `sha2`, `serde_json` and `base64`, and ADR 0028 already checks RS256 by hand.

Three questions had no answer: what the server must parse, which relying party a passkey belongs to, and what a passkey login asks of an account with a second factor.

## Decision

**Written by hand with `ring`, no CBOR.** Registration asks for no attestation (`attestation: "none"`), and the browser sends what its `AuthenticatorAttestationResponse` already gives as plain bytes: `getPublicKey()` (the key as DER `SubjectPublicKeyInfo`), `getPublicKeyAlgorithm()` and `getAuthenticatorData()`. The server never reads the CBOR attestation object nor the COSE key inside the authenticator data: it reads only the fixed fields before them (the hash of the relying party, the flags, the counter, and the credential id). `webauthn.rs` holds the checks of WebAuthn Level 2, sections 7.1 and 7.2, about 250 lines: the client data (`type`, `challenge`, `origin`, and `crossOrigin` not set), the hash of the relying party, the flags, the counter, a 40-line DER reader for the key, and the signature. Two algorithms pass, which every platform authenticator offers: ES256 (COSE -7, P-256, `ECDSA_P256_SHA256_ASN1`) and RS256 (COSE -257, `RSA_PKCS1_2048_8192_SHA256`). Any other is refused at registration.

**The relying party is the host of `CADOCS_PUBLIC_URL`,** without its port, and the origin must be that URL's origin, exactly. Browsers take only a domain name or `localhost` as a relying party, over HTTPS or on `localhost`: an instance reached by an IP address has no passkeys. A passkey made for one host does not work on another, so changing the public URL's host leaves every passkey dead; the account screen still lists them, to be removed.

**Challenges are signed, and stored once used.** A challenge is 16 random bytes, its expiry (10 minutes) and a MAC over them, its purpose (login, or registration by one account) and the account, keyed by `code_key` (new at each start, so a restart voids them). Handing one out writes nothing, so the login screen can fetch one at each load for the browser's autofill without a limit. A challenge that served is written to `passkey_challenges` in the transaction that opens the session or stores the passkey, until it expires: a second use is refused there. The same assertion sent twice fails even from a synced passkey whose counter stays at 0.

**User verification is required, and a passkey stands for both factors.** The browser is asked for `userVerification: "required"`, and the server refuses authenticator data without the UV flag, at registration and at login. A passkey then proves something held (the authenticator) and something known or owned (its PIN or biometrics), so a passkey login asks for neither the app nor the mailed code, as a provider's login does (ADR 0028). Asking for a code on top would make passkeys a slower password.

**Registering needs the current password**, or a session opened in the last 10 minutes for an account with none (step 67), checked again in the write. A stolen session alone must not add a way in. Renaming and removing need only the session: neither adds a way in, and removing one leaves the password or the provider.

**A password reset removes every passkey**, as it unties providers: a reset proves who holds the account, and a passkey added with a stolen password must not outlive it. The app stays on, as before (ADR 0027).

**The counter** must grow, unless it stays 0 on both sides (synced passkeys never count). A counter that goes back is refused as a cloned authenticator, without removing the passkey.

**The login shares the limit of password guesses** (`password_guesses`, per client): each try costs one, as a password does.

## Consequences

- Binary and RSS: no new crate; the checks and routes add tens of kilobytes. Nothing is held between requests but the used challenges, on disk, until they expire.
- The server trusts the key `getPublicKey()` gives at registration: it does not compare it with the COSE key of the authenticator data. A browser that lied would only make a passkey that never logs in.
- With no attestation, the server cannot tell which authenticator made a passkey, nor refuse a model. An operator who needs that is out of scope.
- An instance on an IP address, or one that changes its host, has no working passkeys. `OPERATIONS.md` says so.
- An account whose only login is a passkey does not exist: registering needs a password or a provider first, and both stay.

## Rejected alternatives

- **`webauthn-rs`.** It needs `openssl`, a C library the build avoids (everything else is on rustls and ring), plus `serde_cbor_2` and its own state types, for checks that fit in one file.
- **Parsing the attestation object and the COSE key.** A CBOR reader for data the browser already hands out decoded, and more code to get wrong.
- **Challenges stored when handed out.** Any visitor could fill the table, and the autofill of step 78 asks for one at each load of the login screen.
- **A cookie holding the challenge, as OIDC does.** It does not stop the same assertion from being sent twice, which the table does.
- **A passkey without user verification, plus the second factor.** Most passkeys verify the user anyway, and asking for a code after one is the step passkeys remove.
