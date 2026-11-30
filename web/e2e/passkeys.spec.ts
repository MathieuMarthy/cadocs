// Passkeys (step 78): one added from the account logs in, through a virtual authenticator.

import { expect, type Page } from "@playwright/test";

import { asOwner, test as base } from "./fixtures.ts";
import { PASSWORD, TestServer } from "./server.ts";

/** WebAuthn refuses an IP address as relying party, so this server is `localhost`. */
const test = base.extend({
  server: async ({}, use) => {
    const server = await TestServer.start({}, "localhost");
    await use(server);
    await server.dispose();
  },
});

/** An authenticator that holds discoverable credentials and verifies its user without asking. */
async function authenticator(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
}

async function logOut(page: Page) {
  await page.getByRole("button", { name: "Ada", exact: true }).click();
  await page.getByRole("menuitem", { name: "log out" }).click();
}

test("a passkey added in the account logs in from the autofill and the button, then goes once removed", async ({
  page,
  server,
}) => {
  await authenticator(page);
  await asOwner(page, server);
  await page.goto(`${server.url}/account/security`);
  const keys = page.getByRole("region", { name: "passkeys" });
  await expect(keys).toContainText("no passkey yet");

  await keys.getByLabel("name of the new passkey").fill("laptop");
  await keys.getByLabel("current password").fill(PASSWORD);
  await keys.getByRole("button", { name: "add a passkey" }).click();
  const list = keys.getByRole("list", { name: "your passkeys" });
  await expect(list.getByRole("listitem")).toHaveCount(1);
  await expect(list.getByRole("textbox", { name: "name of laptop" })).toHaveValue("laptop");

  const name = list.getByRole("textbox", { name: "name of laptop" });
  await name.fill("work laptop");
  await list.getByRole("button", { name: "rename" }).click();
  await expect(keys.getByRole("status")).toHaveText("saved");
  await page.reload();
  await expect(list.getByRole("textbox", { name: "name of work laptop" })).toHaveValue("work laptop");

  // A virtual authenticator answers the autofill's request at once, as a person picking the passkey.
  await logOut(page);
  await expect(page).toHaveURL(`${server.url}/w/tests`);
  await page.goto(`${server.url}/account/security`);
  await expect(list).toContainText("last used");

  // With no autofill, the button asks the browser's own dialog.
  await page.addInitScript(() => (PublicKeyCredential.isConditionalMediationAvailable = async () => false));
  await page.reload();
  await logOut(page);
  await expect(page).toHaveURL(`${server.url}/login`);
  // A challenge that expired while the screen stayed open asks for another try.
  await page.route("**/api/v1/auth/passkey", (route) =>
    route.fulfill({
      status: 401,
      contentType: "application/json",
      body: JSON.stringify({ error: { code: "unauthenticated", message: "x", fields: { challenge: "wrong" } } }),
    }),
  );
  await page.getByRole("button", { name: "use a passkey" }).click();
  await expect(page.getByRole("alert")).toHaveText("the passkey took too long. try again.");
  await page.unrouteAll();
  await page.getByRole("button", { name: "use a passkey" }).click();
  await expect(page).toHaveURL(`${server.url}/w/tests`);

  await page.goto(`${server.url}/account/security`);
  await list.getByRole("button", { name: "remove work laptop" }).click();
  await list.getByRole("button", { name: "remove" }).click();
  await expect(keys).toContainText("no passkey yet");

  // The authenticator still holds the credential, which the server now refuses.
  await logOut(page);
  await expect(page).toHaveURL(`${server.url}/login`);
  await page.getByRole("button", { name: "use a passkey" }).click();
  await expect(page.getByRole("alert")).toHaveText("this passkey does not work here any more");
  await expect(page).toHaveURL(`${server.url}/login`);
});

test("a list of passkeys that did not load says so, not that there are none", async ({ page, server }) => {
  await asOwner(page, server);
  await page.route("**/api/v1/me/passkeys", (route) => route.fulfill({ status: 500, body: "" }));
  await page.goto(`${server.url}/account/security`);
  const keys = page.getByRole("region", { name: "passkeys" });
  await expect(keys.getByRole("alert")).toBeVisible();
  await expect(keys).not.toContainText("no passkey yet");
});

/**
 * A passkey manager such as Bitwarden answers in place of the browser, with plain objects that
 * borrow the prototypes of the real ones: their `toJSON()` is the browser's and throws on them.
 */
function asPasskeyManager() {
  const credentials = navigator.credentials;
  const relay = (real: typeof credentials.get) =>
    async function (options?: CredentialRequestOptions) {
      const got = (await real.call(credentials, options)) as PublicKeyCredential | null;
      if (!got) return got;
      const answer = got.response as AuthenticatorAttestationResponse | AuthenticatorAssertionResponse;
      const response =
        "attestationObject" in answer
          ? {
              clientDataJSON: answer.clientDataJSON,
              attestationObject: answer.attestationObject,
              getAuthenticatorData: () => answer.getAuthenticatorData(),
              getPublicKey: () => answer.getPublicKey(),
              getPublicKeyAlgorithm: () => answer.getPublicKeyAlgorithm(),
              getTransports: () => answer.getTransports(),
            }
          : {
              clientDataJSON: answer.clientDataJSON,
              authenticatorData: answer.authenticatorData,
              signature: answer.signature,
              userHandle: answer.userHandle,
            };
      Object.setPrototypeOf(response, Object.getPrototypeOf(answer));
      const made = { id: got.id, rawId: got.rawId, type: got.type, response, getClientExtensionResults: () => ({}) };
      return Object.setPrototypeOf(made, PublicKeyCredential.prototype);
    };
  credentials.create = relay(credentials.create) as typeof credentials.create;
  credentials.get = relay(credentials.get);
}

test("a passkey manager that answers with its own objects registers and logs in", async ({ page, server }) => {
  await authenticator(page);
  await page.addInitScript(asPasskeyManager);
  await asOwner(page, server);
  await page.goto(`${server.url}/account/security`);
  const keys = page.getByRole("region", { name: "passkeys" });
  await keys.getByLabel("name of the new passkey").fill("vault");
  await keys.getByLabel("current password").fill(PASSWORD);
  await keys.getByRole("button", { name: "add a passkey" }).click();
  await expect(keys.getByRole("list", { name: "your passkeys" }).getByRole("listitem")).toHaveCount(1);

  // The autofill answers at once, as in the first test.
  await logOut(page);
  await expect(page).toHaveURL(`${server.url}/w/tests`);
});

// A browser refuses an IP address as relying party, and Bitwarden anything but HTTPS or `localhost`.
base("an instance reached by an IP address offers no passkey, and the account says why", async ({ page, server }) => {
  await authenticator(page);
  await server.session();
  await page.goto(`${server.url}/login`);
  await expect(page.getByRole("button", { name: "log in", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "use a passkey" })).toHaveCount(0);

  await asOwner(page, server);
  await page.goto(`${server.url}/account/security`);
  const keys = page.getByRole("region", { name: "passkeys" });
  await expect(keys).toContainText("passkeys need a domain name, such as localhost, not an IP address");
  await expect(keys.getByRole("button", { name: "add a passkey" })).toHaveCount(0);
});
