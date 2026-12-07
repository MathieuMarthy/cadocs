# Log in through a provider

This page is for whoever runs the server and an OpenID Connect provider, such as Keycloak or Authentik. At its end, the login screen shows a `log in with` button for your provider, and people log in with the account they already have there.

You need cadocs at its final address, as [Set the address and the port](./address) shows, since the provider sends people back to it, and the right to add a client at the provider. Each provider gets an id of your choice, in lowercase letters and digits, such as `keycloak`: it names the button, the settings and the address the provider sends people back to.

Anyone the provider lets through this client gets an account at their first login, unless `CADOCS_REGISTRATION` is `closed`. Let the provider admit only the people the wiki is for.

## Steps

1. At the provider, add a client for cadocs: confidential, with the authorization code flow (Keycloak calls it `standard flow` with `client authentication` on). Set its redirect URI to your address, then `/api/v1/auth/oidc/`, the id, and `/callback`:

   ```
   https://wiki.example.org/api/v1/auth/oidc/keycloak/callback
   ```

   Note the client id and the client secret the provider gives.

2. Find the issuer, the address of the provider's realm or application, and check it:

   ```sh
   curl -s https://sso.example.org/realms/main/.well-known/openid-configuration | grep -o '"issuer": *"[^"]*"'
   ```

   It prints `"issuer":"https://sso.example.org/realms/main"`. Copy the value exactly, with or without its final `/` as printed.

3. Give cadocs the provider, with the id in capitals inside the names:

   ```yaml
       environment:
         CADOCS_OIDC_PROVIDERS: keycloak
         CADOCS_OIDC_KEYCLOAK_ISSUER: https://sso.example.org/realms/main
         CADOCS_OIDC_KEYCLOAK_CLIENT_ID: cadocs
         CADOCS_OIDC_KEYCLOAK_CLIENT_SECRET: the-secret
   ```

4. Restart cadocs and open the login screen. It shows `log in with keycloak`.
5. Click it, log in at the provider as someone with no account in cadocs yet. You come back to cadocs, logged in, with `no workspace`: a workspace admin now invites them, or they create one if `CADOCS_WORKSPACE_CREATION` lets them.
6. Log out and in again through the provider: the same account opens.

People who already have an account with a password link the provider from their account screen, then use either.

## When it fails

The browser lands on the login screen with a message. When the provider or the settings are at fault, the log also holds a line at `warn` that starts with `an OIDC login failed` or `an OIDC login could not start`, then the reason.

- `the discovery document names another issuer`: `CADOCS_OIDC_<ID>_ISSUER` differs from the issuer of step 2, often by a final `/`.
- `answered 401 Unauthorized`: the provider refused the client secret.
- The provider shows its own error page, such as Keycloak's `Invalid parameter: redirect_uri`: the URI of step 1 does not match your address, the id, or the scheme.
- `an account already uses this address. log in with your password, then link the provider on your account screen.`: someone in cadocs already has this address. They log in as before and link the provider, so no one takes an account by giving its address at a provider.
- `this instance does not make accounts for new people.`: `CADOCS_REGISTRATION` is `closed`, or first-run setup is not done yet. Invite the person, then let them link the provider.

## How it works

<!--@include: ../../docs/OPERATIONS.md#single-sign-on-oidc-->
