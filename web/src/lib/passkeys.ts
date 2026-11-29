// Passkeys (ADR 0032): the browser's WebAuthn ceremonies, in the bodies the server takes.

import { api, type Session } from "./api";

export interface Passkey {
  id: string;
  name: string;
  created_at: number;
  last_used_at: number | null;
}

interface Challenge {
  challenge: string;
  rp_id: string;
  user?: { id: string; name: string; display_name: string };
  exclude?: string[];
}

/** Base64url with no padding, as the server reads bytes. */
function b64(bytes: ArrayBuffer) {
  const text = String.fromCharCode(...new Uint8Array(bytes));
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

/**
 * The options go through the browser's JSON helpers (Safari 18.4, Firefox 119), which a browser
 * without them cannot use. The answers do not: a passkey manager such as Bitwarden answers with
 * objects of its own, on which the browser's `toJSON()` throws.
 */
export const passkeysWork = () =>
  !onIpAddress() && typeof PublicKeyCredential !== "undefined" && "parseRequestOptionsFromJSON" in PublicKeyCredential;

/** Browsers refuse an IP address as relying party, IPv4 or IPv6 in brackets (ADR 0032). */
export const onIpAddress = () => /^(\d+\.){3}\d+$|^\[/.test(location.hostname);

/** Algorithms the server checks: ES256, then RS256. */
const ALGORITHMS = [-7, -257].map((alg) => ({ type: "public-key" as const, alg }));

/** Registers a passkey of this device for the account. `current_password` is left out with none. */
export async function addPasskey(name: string, currentPassword: string | null) {
  const asked = await api<Challenge>("GET", "/me/passkeys/challenge");
  const user = asked.user!;
  const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON({
    challenge: asked.challenge,
    rp: { id: asked.rp_id, name: "cadocs" },
    user: { id: user.id, name: user.name, displayName: user.display_name },
    pubKeyCredParams: ALGORITHMS,
    excludeCredentials: (asked.exclude ?? []).map((id) => ({ type: "public-key", id })),
    authenticatorSelection: { residentKey: "required", requireResidentKey: true, userVerification: "required" },
    attestation: "none",
  });
  const made = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
  const response = made.response as AuthenticatorAttestationResponse;
  const key = response.getPublicKey();
  const body: Record<string, unknown> = {
    name,
    client_data_json: b64(response.clientDataJSON),
    authenticator_data: b64(response.getAuthenticatorData()),
    public_key: key && b64(key),
    algorithm: response.getPublicKeyAlgorithm(),
  };
  if (currentPassword !== null) body.current_password = currentPassword;
  return await api<Passkey>("POST", "/me/passkeys", body);
}

/**
 * Logs in with a discoverable credential. `conditional` waits for the person to pick one in the
 * autofill of the email field, and `null` means the browser gave none.
 */
export async function passkeyLogin(conditional?: AbortSignal) {
  const asked = await api<Challenge>("GET", "/auth/passkey/challenge");
  const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON({
    challenge: asked.challenge,
    rpId: asked.rp_id,
    userVerification: "required",
  });
  const options: CredentialRequestOptions = conditional
    ? { publicKey, mediation: "conditional", signal: conditional }
    : { publicKey };
  const got = (await navigator.credentials.get(options)) as PublicKeyCredential | null;
  if (!got) return null;
  const response = got.response as AuthenticatorAssertionResponse;
  return await api<Session>("POST", "/auth/passkey", {
    id: b64(got.rawId),
    client_data_json: b64(response.clientDataJSON),
    authenticator_data: b64(response.authenticatorData),
    signature: b64(response.signature),
    user_handle: response.userHandle ? b64(response.userHandle) : undefined,
  });
}
