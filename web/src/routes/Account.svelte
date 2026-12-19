<script module lang="ts">
  /** The sections of the person's settings, each at `/account/<section>` (step 79). */
  export const SECTIONS = ["profile", "security", "preferences", "notifications", "plugins", "delete"] as const;
  export type Section = (typeof SECTIONS)[number];
</script>

<script lang="ts">
  import { untrack } from "svelte";

  import Confirm from "../components/Confirm.svelte";
  import Field from "../components/Field.svelte";
  import Select from "../components/Select.svelte";
  import Shell from "../components/Shell.svelte";
  import Time from "../components/Time.svelte";
  import { copy } from "../lib/actions";
  import { api, ApiError, type User } from "../lib/api";
  import { describe, Form } from "../lib/form.svelte";
  import { addPasskey, onIpAddress, type Passkey, passkeysWork } from "../lib/passkeys";
  import { app, mailFeatures, signOut, updateUser } from "../lib/session.svelte";
  import { currentLanguage, type Key, LANGUAGES, t } from "../lib/i18n";
  import { notify } from "../lib/notice.svelte";
  import { type Installed, labelOf } from "../lib/plugins.svelte";
  import { route } from "../lib/router.svelte";
  import { ORDER, setTheme, theme, type Theme } from "../lib/theme.svelte";

  let { section }: { section: Section } = $props();

  const titles: Record<Section, Key> = {
    profile: "account.profile",
    security: "account.security",
    preferences: "account.preferences",
    notifications: "account.notificationsAll",
    plugins: "plugins.title",
    delete: "account.delete",
  };

  const user = app.session!.user;

  // The profile: what others see, changed without a password.
  let name = $state(user.name);
  let profileSaved = $state(false);
  const profile = new Form();

  async function saveProfile(event: SubmitEvent) {
    event.preventDefault();
    profileSaved = false;
    if (name === app.session!.user.name) {
      profileSaved = true;
      return;
    }
    profileSaved = await profile.run(async () => {
      await updateUser(await api<User>("PATCH", "/me", { name }));
    });
  }

  // Preferences: the language is the account's, the theme the browser's.
  /** `""` follows the browser's. */
  let language = $state(user.language ?? "");
  /** Each language in its own words, so a person finds theirs whatever is on screen. */
  const ownName = (code: string) =>
    new Intl.DisplayNames(code, { type: "language" }).of(code)!.toLocaleLowerCase(code);
  let languageSaved = $state(false);
  const preferences = new Form();

  async function saveLanguage(event: SubmitEvent) {
    event.preventDefault();
    languageSaved = false;
    const chosen = language || null;
    if (chosen === (app.session!.user.language ?? null)) {
      languageSaved = true;
      return;
    }
    const shown = currentLanguage();
    languageSaved = await preferences.run(async () => {
      await updateUser(await api<User>("PATCH", "/me", { language: chosen }));
    });
    // A new language draws this screen again: only a notice outlives that.
    if (languageSaved && currentLanguage() !== shown) notify(t("account.saved"));
  }

  // How one logs in: the server asks the current password for either.
  let email = $state(user.email);
  let password = $state("");
  let currentPassword = $state("");
  let loginSaved = $state("");
  const login = new Form();
  // With a relay, a new email waits for the code mailed to it (ADR 0026).
  let pending = $state("");
  let proofCode = $state("");
  const proof = new Form();

  async function saveLogin(event: SubmitEvent) {
    event.preventDefault();
    loginSaved = "";
    const changes: Record<string, string> = {};
    if (email !== app.session!.user.email) changes.email = email;
    if (password) changes.password = password;
    if (Object.keys(changes).length === 0) {
      login.problem = t("account.nothing");
      return;
    }
    if (currentPassword) changes.current_password = currentPassword;
    // Lowercased as the server stores it: a different answer means the new email waits for a code.
    const asked = changes.email?.trim().toLowerCase();
    const done = await login.run(async () => {
      const saved = await api<User>("PATCH", "/me", changes);
      updateUser(saved);
      // A save without an email leaves a code that waits.
      if (asked !== undefined) {
        pending = asked !== saved.email ? asked : "";
        proofCode = "";
        proof.problem = null;
      }
      email = saved.email;
      password = "";
      currentPassword = "";
    });
    if (done) {
      const waits = asked !== undefined && pending;
      loginSaved = waits ? t("login.codeSent", { email: pending }) : t("account.saved");
    }
  }

  async function proveEmail(event: SubmitEvent) {
    event.preventDefault();
    const done = await proof.run(async () => {
      const saved = await api<User>("POST", "/me/email/confirm", { email: pending, code: proofCode });
      updateUser(saved);
      email = saved.email;
    });
    if (done) {
      pending = "";
      loginSaved = t("account.emailChanged");
    }
  }

  // The second factor by mail (ADR 0026), offered only with a relay.
  /** `null` until the server says, so neither answer shows before it. */
  let mail = $state<boolean | null>(null);
  mailFeatures().then((read) => {
    mail = read.mail;
    providers = read.oidc;
  });

  // Single sign-on (ADR 0028): the providers the instance has, and the ones tied to this account.
  let providers = $state<string[]>([]);
  let linked = $state<string[]>([]);
  const sso = new Form();
  const ssoOutcome = $derived(new URLSearchParams(route.search).get("oidc"));
  /**
   * Whether the account has a password, which linking and deleting ask for: a stolen session must
   * not tie its own provider, nor delete the account. One made by a provider has none.
   */
  let hasPassword = $state(true);
  let ssoCurrentPassword = $state("");
  api<{ providers: string[]; password: boolean }>("GET", "/me/identities").then((read) => {
    linked = read.providers;
    hasPassword = read.password;
  });

  async function link(provider: string) {
    const body = hasPassword ? { current_password: ssoCurrentPassword } : {};
    await sso.run(async () => {
      const started = await api<{ url: string }>("POST", `/me/identities/${provider}`, body);
      location.assign(started.url);
    });
  }

  async function unlink(provider: string) {
    const done = await sso.run(() => api("DELETE", `/me/identities/${provider}`));
    if (done) linked = linked.filter((id) => id !== provider);
  }
  let factorCode = $state("");
  let factorSent = $state(false);
  let factorPassword = $state("");
  const factor = new Form();

  async function sendFactorCode() {
    factorSent = await factor.run(() => api("POST", "/me/email-2fa"));
    factorCode = "";
  }

  async function turnFactorOn(event: SubmitEvent) {
    event.preventDefault();
    const done = await factor.run(() => api("POST", "/me/email-2fa/confirm", { code: factorCode }));
    if (done) {
      updateUser({ ...app.session!.user, email_2fa: true });
      factorSent = false;
    }
  }

  async function turnFactorOff(event: SubmitEvent) {
    event.preventDefault();
    const body = factorPassword ? { current_password: factorPassword } : {};
    const done = await factor.run(() => api("DELETE", "/me/email-2fa", body));
    if (done) {
      updateUser({ ...app.session!.user, email_2fa: false });
      factorPassword = "";
    }
  }

  // Notifications by mail (step 42), offered only with a relay.
  const notifying = new Form();

  async function chooseNotifications(enabled: boolean) {
    const done = await notifying.run(() => api("PUT", "/me/email-notifications", { enabled }));
    if (done) updateUser({ ...app.session!.user, email_notifications: enabled });
  }

  // The authenticator app (RFC 6238), which needs no relay.
  interface TotpSetup {
    secret: string;
    uri: string;
  }
  interface Recovery {
    recovery_codes: string[];
  }
  let totpPassword = $state("");
  let totpSetup = $state<TotpSetup | null>(null);
  let totpCode = $state("");
  /** The QR code of the setup, once its module loaded. */
  let qr = $state<{ size: number; path: string } | null>(null);
  /** Recovery codes just made, shown this once. */
  let recovery = $state<string[]>([]);
  const totp = new Form();

  /** The dark modules as one SVG path, drawn with no `{@html}`. Loaded only for a setup. */
  async function drawQr(uri: string) {
    const { encode } = await import("uqr");
    const { data, size } = encode(uri, { ecc: "M", border: 2 });
    let path = "";
    data.forEach((row, y) =>
      row.forEach((dark, x) => {
        if (dark) path += `M${x},${y}h1v1h-1z`;
      }),
    );
    qr = { size, path };
  }

  /** The key in groups of four, as apps print it. */
  const grouped = (secret: string) => secret.match(/.{1,4}/g)?.join(" ") ?? secret;

  async function startTotp(event: SubmitEvent) {
    event.preventDefault();
    const body = totpPassword ? { current_password: totpPassword } : {};
    let started: TotpSetup | null = null;
    const done = await totp.run(async () => {
      started = await api<TotpSetup>("POST", "/me/totp", body);
    });
    if (done && started) {
      const setup: TotpSetup = started;
      totpSetup = setup;
      totpPassword = "";
      totpCode = "";
      qr = null;
      // Without the QR code, the key still works typed.
      drawQr(setup.uri).catch(() => (qr = null));
    }
  }

  async function confirmTotp(event: SubmitEvent) {
    event.preventDefault();
    const done = await totp.run(async () => {
      const answer = await api<Recovery>("POST", "/me/totp/confirm", { code: totpCode });
      recovery = answer.recovery_codes;
    });
    if (done) {
      updateUser({ ...app.session!.user, totp: true });
      totpSetup = null;
      qr = null;
    }
  }

  function cancelTotp() {
    totpSetup = null;
    qr = null;
    totp.problem = null;
    totp.fields = {};
  }

  /**
   * New recovery codes or the app off: both need the password. Buttons, not submits, so Enter in
   * the password field does neither.
   */
  async function changeTotp(action: "codes" | "off") {
    const body = totpPassword ? { current_password: totpPassword } : {};
    const done =
      action === "codes"
        ? await totp.run(async () => {
            const answer = await api<Recovery>("POST", "/me/totp/recovery-codes", body);
            recovery = answer.recovery_codes;
          })
        : await totp.run(() => api("DELETE", "/me/totp", body));
    if (!done) return;
    totpPassword = "";
    if (action !== "codes") updateUser({ ...app.session!.user, totp: false });
  }

  // Passkeys (ADR 0032): adding one asks the password, or a fresh login for an account with none.
  let passkeys = $state<Passkey[]>([]);
  let passkeyName = $state("");
  let passkeyPassword = $state("");
  /** Names typed in the rows, by passkey id, until saved. */
  let drafts = $state<Record<string, string>>({});
  let passkeySaved = $state(false);
  const keys = new Form();
  const keyRows = new Form();
  /** A list that did not load must not read as none. */
  let passkeysRead = $state(false);
  /** The row whose rename the server refused, which shows why. */
  let renaming = $state("");
  api<{ passkeys: Passkey[] }>("GET", "/me/passkeys").then(
    (read) => {
      passkeys = read.passkeys;
      passkeysRead = true;
    },
    (error) => (keyRows.problem = describe(error)),
  );

  function explainKey(error: unknown) {
    if (error instanceof ApiError) return describe(error);
    if (error instanceof DOMException) {
      // Cancelled by the person: nothing to say. A credential this account has already: say so.
      if (error.name === "NotAllowedError") return null;
      if (error.name === "InvalidStateError") return t("account.passkeyTaken");
    }
    return t("login.passkeyFailed");
  }

  async function addKey(event: SubmitEvent) {
    event.preventDefault();
    passkeySaved = false;
    await keys.run(async () => {
      const added = await addPasskey(passkeyName, hasPassword ? passkeyPassword : null);
      passkeys = [...passkeys, added];
      passkeyName = "";
      passkeyPassword = "";
    }, explainKey);
    // The fields of the form show their own; the others are the ceremony's.
    const ceremony = Object.keys(keys.fields).filter((field) => !["name", "current_password", "session"].includes(field));
    if (ceremony.length > 0) keys.problem = t(keys.fields.id === "taken" ? "account.passkeyTaken" : "account.passkeyRefused");
  }

  async function renameKey(event: SubmitEvent, key: Passkey) {
    event.preventDefault();
    passkeySaved = false;
    const name = drafts[key.id] ?? key.name;
    renaming = key.id;
    passkeySaved = await keyRows.run(() => api("PATCH", `/me/passkeys/${key.id}`, { name }));
    if (passkeySaved) {
      key.name = name.trim();
      delete drafts[key.id];
    }
  }

  async function removeKey(key: Passkey) {
    passkeySaved = false;
    // Gone already, from another tab, is done too.
    const done = await keyRows.run(() =>
      api("DELETE", `/me/passkeys/${key.id}`).catch((error) => {
        if (!(error instanceof ApiError && error.status === 404)) throw error;
      }),
    );
    if (done) passkeys = passkeys.filter((other) => other.id !== key.id);
  }

  // User plugins: a choice applies the next time the app loads, as loaded code cannot be taken back.
  let plugins = $state<Installed[] | null>(null);
  const pluginForm = new Form();
  $effect(() => {
    // Only the section is tracked: a failed load is not retried by its own busy state.
    if (section !== "plugins") return;
    untrack(() => {
      if (plugins !== null) return;
      void pluginForm.run(async () => {
        ({ plugins } = await api<{ plugins: Installed[] }>("GET", "/me/plugins"));
      });
    });
  });

  async function choosePlugin(plugin: Installed, input: HTMLInputElement) {
    const enabled = input.checked;
    const done = await pluginForm.run(() => api("PUT", `/me/plugins/${plugin.id}`, { enabled }));
    if (done) plugin.enabled = enabled;
    else input.checked = !enabled;
  }

  const removal = new Form();
  let removalPassword = $state("");

  async function remove() {
    const body = hasPassword ? { current_password: removalPassword } : {};
    const done = await removal.run(() => api("DELETE", "/me", body));
    if (done) signOut();
  }

  /** An account with no password links a provider or deletes itself only from a fresh login. */
  async function logInAgain(form: Form) {
    if (await form.run(() => api("POST", "/auth/logout"))) signOut();
  }
</script>

{#snippet stale(form: Form)}
  <p class="problem" role="alert">{t("account.stale")}</p>
  <div class="actions">
    <button class="button" type="button" disabled={form.busy} onclick={() => logInAgain(form)}>
      {t("account.logInAgain")}
    </button>
  </div>
{/snippet}

<Shell title={t("shell.account")} crumbWorkspace={false} bare>
  <main class="settings">
    <nav class="ui" aria-label={t("account.sections")}>
      <ul class="rows">
        {#each SECTIONS as name (name)}
          <li>
            <a class="row" href="/account/{name}" aria-current={name === section ? "page" : undefined}>
              {t(titles[name])}
            </a>
          </li>
        {/each}
      </ul>
    </nav>

    <div class="content">
      <h1>{t("shell.account")}</h1>
      {#if section === "profile"}
        <section aria-labelledby="profile-heading">
          <h2 id="profile-heading">{t("account.profile")}</h2>
          <form aria-labelledby="profile-heading" onsubmit={saveProfile}>
            <Field
              label={t("form.name")}
              bind:value={name}
              autocomplete="name"
              required
              problem={profile.field("name")}
              oninput={() => (profileSaved = false)}
            />
            {#if profile.problem}<p class="problem" role="alert">{profile.problem}</p>{/if}
            {#if profileSaved}<p class="notice" role="status">{t("account.saved")}</p>{/if}
            <button class="button" disabled={profile.busy}>{t("account.save")}</button>
          </form>
        </section>
      {:else if section === "security"}
        <section aria-labelledby="security-heading">
          <h2 id="security-heading">{t("account.security")}</h2>
          <section aria-labelledby="login-heading">
            <h3 id="login-heading">{t("account.login")}</h3>
            <form aria-labelledby="login-heading" onsubmit={saveLogin}>
              <Field
                label={t("form.email")}
                type="email"
                bind:value={email}
                autocomplete="email"
                required
                problem={login.field("email")}
                oninput={() => (loginSaved = "")}
              />
              <Field
                label={t("form.newPassword")}
                type="password"
                bind:value={password}
                autocomplete="new-password"
                problem={login.field("password")}
                oninput={() => (loginSaved = "")}
              />
              <Field
                label={t("form.currentPassword")}
                type="password"
                bind:value={currentPassword}
                autocomplete="current-password"
                problem={login.field("current_password")}
              />
              <p class="meta">{t("account.needsCurrent")}</p>
              {#if login.problem}<p class="problem" role="alert">{login.problem}</p>{/if}
              {#if loginSaved}<p class="notice" role="status">{loginSaved}</p>{/if}
              <button class="button" disabled={login.busy}>{t("account.save")}</button>
            </form>
            {#if pending}
              <form aria-label={t("account.newEmail")} onsubmit={proveEmail}>
                <Field
                  label={t("form.code")}
                  bind:value={proofCode}
                  inputmode="numeric"
                  autocomplete="one-time-code"
                  spellcheck="false"
                  required
                  problem={proof.field("code")}
                />
                {#if proof.problem}<p class="problem" role="alert">{proof.problem}</p>{/if}
                {#if proof.field("email")}<p class="problem" role="alert">{t("account.emailTaken")}</p>{/if}
                <button class="button" disabled={proof.busy}>{t("account.changeEmail")}</button>
              </form>
            {/if}
          </section>

          {#if mail}
            <section aria-labelledby="factor-heading">
              <h3 id="factor-heading">{t("account.factor")}</h3>
              {#if app.session!.user.email_2fa}
                <p class="meta">{t("account.factorOn", { email: app.session!.user.email })}</p>
                {#if app.session!.user.totp}<p class="meta">{t("account.factorAfterApp")}</p>{/if}
                <form aria-labelledby="factor-heading" onsubmit={turnFactorOff}>
                  <Field
                    label={t("form.currentPassword")}
                    type="password"
                    bind:value={factorPassword}
                    autocomplete="current-password"
                    required
                    problem={factor.field("current_password")}
                  />
                  {#if factor.problem}<p class="problem" role="alert">{factor.problem}</p>{/if}
                  <button class="button secondary" disabled={factor.busy}>{t("account.turnOff")}</button>
                </form>
              {:else if factorSent}
                <p class="notice" role="status">
                  {t("login.codeSent", { email: app.session!.user.email })}
                </p>
                <form aria-labelledby="factor-heading" onsubmit={turnFactorOn}>
                  <Field
                    label={t("form.code")}
                    bind:value={factorCode}
                    inputmode="numeric"
                    autocomplete="one-time-code"
                    spellcheck="false"
                    required
                    problem={factor.field("code")}
                  />
                  {#if factor.problem}<p class="problem" role="alert">{factor.problem}</p>{/if}
                  <div class="actions">
                    <button class="button" disabled={factor.busy}>{t("account.turnOn")}</button>
                    <button class="button secondary" type="button" disabled={factor.busy} onclick={sendFactorCode}>
                      {t("login.resend")}
                    </button>
                  </div>
                </form>
              {:else}
                <p class="meta">{t("account.factorOff")}</p>
                {#if factor.problem}<p class="problem" role="alert">{factor.problem}</p>{/if}
                <div class="actions">
                  <button class="button" type="button" disabled={factor.busy} onclick={sendFactorCode}>
                    {t("account.turnOn")}
                  </button>
                </div>
              {/if}
            </section>
          {/if}

          {#if providers.length > 0 || linked.length > 0}
            <section aria-labelledby="sso-heading">
              <h3 id="sso-heading">{t("account.sso")}</h3>
              {#if ssoOutcome === "linked"}
                <p class="notice" role="status">{t("account.ssoLinked")}</p>
              {:else if ssoOutcome === "taken"}
                <p class="problem" role="alert">{t("account.ssoTaken")}</p>
              {:else if ssoOutcome}
                <p class="problem" role="alert">{t("account.ssoFailed")}</p>
              {/if}
              {#if sso.problem}<p class="problem" role="alert">{sso.problem}</p>{/if}
              {#if sso.fields.session}{@render stale(sso)}{/if}
              {#if hasPassword && providers.some((id) => !linked.includes(id))}
                <Field
                  label={t("form.currentPassword")}
                  type="password"
                  bind:value={ssoCurrentPassword}
                  autocomplete="current-password"
                  problem={sso.field("current_password")}
                />
              {/if}
              <ul class="providers">
                {#each new Set([...providers, ...linked]) as provider (provider)}
                  <li>
                    <span>{provider}: {t(linked.includes(provider) ? "account.ssoOn" : "account.ssoOff")}</span>
                    {#if linked.includes(provider)}
                      <button class="button secondary" type="button" disabled={sso.busy} onclick={() => unlink(provider)}>
                        {t("account.ssoUnlink")}
                      </button>
                    {:else if providers.includes(provider)}
                      <button class="button secondary" type="button" disabled={sso.busy} onclick={() => link(provider)}>
                        {t("account.ssoLink")}
                      </button>
                    {/if}
                  </li>
                {/each}
              </ul>
              {#if user.totp && linked.length > 0}<p class="meta">{t("account.ssoNoFactor")}</p>{/if}
            </section>
          {/if}

          <section aria-labelledby="totp-heading">
            <h3 id="totp-heading">{t("account.totp")}</h3>
            {#if recovery.length > 0}
              <p class="notice" role="status">{t("account.recoveryHint")}</p>
              <ol class="recovery" aria-label={t("account.recoveryCodes")}>
                {#each recovery as code (code)}<li>{code}</li>{/each}
              </ol>
              <div class="actions">
                <button
                  class="button secondary"
                  type="button"
                  onclick={() => copy(recovery.join("\n"), t("account.recoveryCopied"), t("account.recoveryCopyFailed"))}
                >
                  {t("account.recoveryCopy")}
                </button>
                <button class="button" type="button" onclick={() => (recovery = [])}>{t("account.recoveryDone")}</button>
              </div>
            {:else if app.session!.user.totp}
              <p class="meta">{t("account.totpOn")}</p>
              <form aria-labelledby="totp-heading" onsubmit={(event) => event.preventDefault()}>
                <Field
                  label={t("form.currentPassword")}
                  type="password"
                  bind:value={totpPassword}
                  autocomplete="current-password"
                  required
                  problem={totp.field("current_password")}
                />
                {#if totp.problem}<p class="problem" role="alert">{totp.problem}</p>{/if}
                <div class="actions">
                  <button class="button secondary" type="button" disabled={totp.busy} onclick={() => changeTotp("codes")}>
                    {t("account.recoveryNew")}
                  </button>
                  <button class="button secondary" type="button" disabled={totp.busy} onclick={() => changeTotp("off")}>
                    {t("account.turnOff")}
                  </button>
                </div>
              </form>
            {:else if totpSetup}
              <p class="meta">{t("account.totpScan")}</p>
              <div class="qr">
                {#if qr}
                  <svg viewBox="0 0 {qr.size} {qr.size}" role="img" aria-label={t("account.totpQr")}>
                    <path d={qr.path} />
                  </svg>
                {/if}
              </div>
              <p class="meta">{t("account.totpKey")} <code class="secret">{grouped(totpSetup.secret)}</code></p>
              <form aria-labelledby="totp-heading" onsubmit={confirmTotp}>
                <Field
                  label={t("account.totpCode")}
                  bind:value={totpCode}
                  inputmode="numeric"
                  autocomplete="one-time-code"
                  spellcheck="false"
                  required
                  problem={totp.field("code")}
                />
                {#if totp.problem}<p class="problem" role="alert">{totp.problem}</p>{/if}
                <div class="actions">
                  <button class="button" disabled={totp.busy}>{t("account.turnOn")}</button>
                  <button class="button secondary" type="button" disabled={totp.busy} onclick={cancelTotp}>
                    {t("common.cancel")}
                  </button>
                </div>
              </form>
            {:else}
              <p class="meta">{t("account.totpOff")}</p>
              <form aria-labelledby="totp-heading" onsubmit={startTotp}>
                <Field
                  label={t("form.currentPassword")}
                  type="password"
                  bind:value={totpPassword}
                  autocomplete="current-password"
                  required
                  problem={totp.field("current_password")}
                />
                {#if totp.problem}<p class="problem" role="alert">{totp.problem}</p>{/if}
                <button class="button" disabled={totp.busy}>{t("account.totpSetUp")}</button>
              </form>
            {/if}
          </section>

          <section aria-labelledby="passkeys-heading">
            <h3 id="passkeys-heading">{t("account.passkeys")}</h3>
            <p class="meta">{t("account.passkeysHint")}</p>
            {#if passkeysRead && passkeys.length === 0}
              <p class="meta">{t("account.passkeysNone")}</p>
            {:else if passkeys.length > 0}
              <ul class="passkeys" aria-label={t("account.passkeysList")}>
                {#each passkeys as key (key.id)}
                  <li>
                    <form class="actions" onsubmit={(event) => renameKey(event, key)}>
                      <Field
                        label={t("account.passkeyName", { name: key.name })}
                        value={drafts[key.id] ?? key.name}
                        oninput={(event) => (drafts[key.id] = event.currentTarget.value)}
                        required
                        problem={renaming === key.id ? keyRows.field("name") : null}
                      />
                      <button class="button secondary" disabled={keyRows.busy}>{t("account.passkeyRename")}</button>
                      <Confirm
                        label={t("account.passkeyRemove", { name: key.name })}
                        confirm={t("account.passkeyRemoveConfirm")}
                        danger
                        disabled={keyRows.busy}
                        onconfirm={() => removeKey(key)}
                      />
                    </form>
                    <p class="meta">
                      {t("account.passkeyAdded")} <Time value={key.created_at} /> ·
                      {#if key.last_used_at}
                        {t("account.passkeyUsed")} <Time value={key.last_used_at} />
                      {:else}
                        {t("account.passkeyNeverUsed")}
                      {/if}
                    </p>
                  </li>
                {/each}
              </ul>
            {/if}
            {#if keyRows.problem}<p class="problem" role="alert">{keyRows.problem}</p>{/if}
            {#if passkeySaved}<p class="notice" role="status">{t("account.saved")}</p>{/if}
            {#if passkeysWork()}
              <form aria-label={t("account.passkeyAdd")} onsubmit={addKey}>
                <Field
                  label={t("account.passkeyNewName")}
                  bind:value={passkeyName}
                  required
                  problem={keys.field("name")}
                />
                {#if hasPassword}
                  <Field
                    label={t("form.currentPassword")}
                    type="password"
                    bind:value={passkeyPassword}
                    autocomplete="current-password"
                    required
                    problem={keys.field("current_password")}
                  />
                {/if}
                {#if keys.problem}<p class="problem" role="alert">{keys.problem}</p>{/if}
                {#if keys.fields.session}{@render stale(keys)}{/if}
                <button class="button" disabled={keys.busy}>{t("account.passkeyAdd")}</button>
              </form>
            {:else if onIpAddress()}
              <p class="meta">{t("account.passkeysNoIp")}</p>
            {/if}
          </section>
        </section>
      {:else if section === "preferences"}
        <section aria-labelledby="preferences-heading">
          <h2 id="preferences-heading">{t("account.preferences")}</h2>
          <form aria-labelledby="preferences-heading" onsubmit={saveLanguage}>
            <Select
              label={t("account.language")}
              bind:value={language}
              options={[
                { value: "", label: t("account.languageAuto") },
                ...LANGUAGES.map((value) => ({ value, label: ownName(value) })),
              ]}
              problem={preferences.field("language")}
              onchange={() => (languageSaved = false)}
            />
            {#if preferences.problem}<p class="problem" role="alert">{preferences.problem}</p>{/if}
            {#if languageSaved}<p class="notice" role="status">{t("account.saved")}</p>{/if}
            <button class="button" disabled={preferences.busy}>{t("account.save")}</button>
          </form>
          <!-- The theme is this browser's, so it applies at once, with nothing to save. -->
          <div class="theme">
            <Select
              label={t("account.theme")}
              value={theme.current}
              options={ORDER.map((value) => ({ value, label: t(`theme.${value}`) }))}
              onchange={(event) => setTheme(event.currentTarget.value as Theme)}
            />
          </div>
        </section>
      {:else if section === "notifications"}
        <section aria-labelledby="notifications-heading">
          <h2 id="notifications-heading">{t("account.notificationsAll")}</h2>
          {#if mail}
            <h3>{t("account.notifications")}</h3>
            <p class="meta">
              {t(app.session!.user.email_notifications ? "account.notificationsOn" : "account.notificationsOff")}
            </p>
            {#if notifying.problem}<p class="problem" role="alert">{notifying.problem}</p>{/if}
            <div class="actions">
              <button
                class="button"
                class:secondary={app.session!.user.email_notifications}
                type="button"
                disabled={notifying.busy}
                onclick={() => chooseNotifications(!app.session!.user.email_notifications)}
              >
                {t(app.session!.user.email_notifications ? "account.turnOff" : "account.turnOn")}
              </button>
            </div>
          {:else if mail === false}
            <p class="meta">{t("account.notificationsNoMail")}</p>
          {/if}
        </section>
      {:else if section === "plugins"}
        <section aria-labelledby="plugins-heading">
          <h2 id="plugins-heading">{t("plugins.title")}</h2>
          <p class="meta">{t("plugins.userHint")}</p>
          {#if pluginForm.problem}<p class="problem" role="alert">{pluginForm.problem}</p>{/if}
          {#if plugins?.length === 0}<p class="meta">{t("plugins.noUser")}</p>{/if}
          <ul class="records">
            {#each plugins ?? [] as plugin (plugin.id)}
              <li class="record">
                <div class="record-who">{labelOf(plugin.name)} <span>{plugin.id} {plugin.version}</span>
                  {#if plugin.description}<p class="record-note">{labelOf(plugin.description)}</p>{/if}
                </div>
                <label class="check">
                  <input
                    type="checkbox"
                    checked={plugin.enabled}
                    disabled={pluginForm.busy}
                    aria-label={t("plugins.useOf", { name: labelOf(plugin.name) })}
                    onchange={(event) => void choosePlugin(plugin, event.currentTarget)}
                  />
                  <span>{t("plugins.use")}</span>
                </label>
              </li>
            {/each}
          </ul>
        </section>
      {:else}
        <section aria-labelledby="delete-heading">
          <h2 id="delete-heading">{t("account.delete")}</h2>
          <p class="meta">{t("account.deleteHint")}</p>
          {#if hasPassword}
            <Field
              label={t("form.currentPassword")}
              type="password"
              bind:value={removalPassword}
              autocomplete="current-password"
              problem={removal.field("current_password")}
            />
          {/if}
          {#if removal.problem}<p class="problem" role="alert">{removal.problem}</p>{/if}
          {#if removal.fields.session}{@render stale(removal)}{/if}
          <div class="actions">
            <Confirm
              label={t("account.delete")}
              confirm={t("account.delete")}
              danger
              disabled={removal.busy}
              onconfirm={remove}
            />
          </div>
        </section>
      {/if}
    </div>
  </main>
</Shell>

<style>
  /* The list of sections on the left of the screen, the shown one centered beside it. */
  .settings {
    display: grid;
    grid-template-columns: minmax(180px, 240px) minmax(0, 1fr);
    align-items: start;
  }

  .settings nav {
    position: sticky;
    top: 0;
    padding: var(--space-14) var(--space-3);
  }

  /* A grid item with auto margins shrinks to its content: the column keeps its measure. */
  .settings .content {
    width: 100%;
  }

  .content > section > h2 {
    margin-top: 0;
  }

  /* Brut's `heading-3`, for the parts of a section, a rule between two. */
  .settings h3 {
    margin: 0 0 var(--space-3);
    font-family: var(--font-mono);
    font-size: 15px;
    font-weight: 600;
    line-height: 1.3;
  }

  .settings section section + section {
    margin-top: var(--space-6);
    padding-top: var(--space-6);
    border-top: 1px solid var(--line);
  }

  .theme {
    margin-top: var(--space-6);
  }

  @media (max-width: 840px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
    }

    /* Above the section, the list takes one or two lines, not five. */
    .settings nav {
      position: static;
      padding: var(--space-3) var(--space-4);
      border-bottom: 1px solid var(--line);
    }

    .settings nav .rows {
      display: flex;
      flex-wrap: wrap;
      gap: var(--space-1);
    }
  }

  .providers {
    list-style: none;
    padding: 0;
    display: grid;
    gap: var(--space-3);
  }
  .passkeys {
    list-style: none;
    padding: 0;
    display: grid;
    gap: var(--space-4);
  }
  .providers li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }
  /* Dark on light in both themes: not every app reads a QR code drawn the other way round. */
  .qr {
    width: 200px;
    height: 200px;
    margin: var(--space-4) 0;
    border: 1px solid var(--line);
    background: #f5f5f4;
  }

  .qr svg {
    display: block;
    width: 100%;
    height: 100%;
    fill: #141414;
    shape-rendering: crispEdges;
  }

  .secret {
    font-family: var(--font-mono);
    color: var(--ink);
    user-select: all;
  }

  .recovery {
    columns: 2;
    margin: var(--space-4) 0;
    padding-left: var(--space-6);
    font-family: var(--font-mono);
    font-size: 13px;
  }
</style>
