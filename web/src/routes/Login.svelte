<script lang="ts">
  import { onMount } from "svelte";

  import Field from "../components/Field.svelte";
  import Solo from "../components/Solo.svelte";
  import { api, ApiError, type Session } from "../lib/api";
  import { describe, Form } from "../lib/form.svelte";
  import { passkeyLogin, passkeysWork } from "../lib/passkeys";
  import { app, mailFeatures, signIn, type MailFeatures } from "../lib/session.svelte";
  import { t, type Key } from "../lib/i18n";
  import { route } from "../lib/router.svelte";

  let email = $state("");
  let password = $state("");
  /** The second factor (ADR 0026): once the server mailed a code, the form takes it. */
  let code = $state("");
  let codeAsked = $state(false);
  /** The authenticator app, which takes the place of the code by mail when both are on. */
  let totp = $state("");
  let totpAsked = $state(false);
  const form = new Form();
  /** Why the server sent a provider's login back here (`/login?oidc=`). */
  const oidcProblem = new URLSearchParams(route.search).get("oidc");

  /** Unknown at first, and nothing shows until then. */
  let features = $state<MailFeatures | null>(null);
  mailFeatures().then((read) => (features = read));

  /** The autofill's request, which the passkey button ends: a browser takes one at a time. */
  let autofill: AbortController | null = null;
  let gone = false;

  /** Offers passkeys in the autofill of the email field, where the browser can. */
  async function offerPasskeys() {
    if (gone) return;
    // Made before any wait, so the button or leaving the screen can end it from the start.
    const waiting = (autofill = new AbortController());
    if (!(await PublicKeyCredential.isConditionalMediationAvailable?.()) || waiting.signal.aborted) return;
    // Not through `form`: waiting for a pick must leave the password form free.
    const session = await passkeyLogin(waiting.signal).catch((error) => {
      form.problem = explainPasskey(error);
      // A refused pick: the next one needs a new challenge. Each takes a person, so no loop.
      // Not once the button took over, whose own end offers the autofill again.
      if (error instanceof ApiError && error.status === 401 && autofill === waiting) offerPasskeys();
      return null;
    });
    if (session) await signIn(session);
  }

  onMount(() => {
    if (passkeysWork()) offerPasskeys();
    return () => {
      gone = true;
      autofill?.abort();
    };
  });

  /** A challenge served 10 minutes, which a login screen left open can outlive. */
  const refusal = (fields: Record<string, string>) =>
    t(fields.challenge ? "login.passkeyExpired" : "login.passkeyRefused");

  function explainPasskey(error: unknown) {
    if (error instanceof ApiError) return error.status === 401 ? refusal(error.fields) : describe(error);
    // Cancelled by the person, or ended for the other request: nothing to say.
    if (error instanceof DOMException && ["NotAllowedError", "AbortError"].includes(error.name)) return null;
    return t("login.passkeyFailed");
  }

  /** The browser's own dialog, then the autofill again if no login came of it. */
  async function withPasskey() {
    autofill?.abort();
    let session: Session | null = null;
    await form.run(async () => (session = await passkeyLogin()), explainPasskey);
    // A refused ceremony names a field of the passkey's, not of this form.
    if (Object.keys(form.fields).length > 0) {
      form.problem = refusal(form.fields);
      form.fields = {};
    }
    if (session) await signIn(session);
    else offerPasskeys();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (totpAsked) await logIn("", totp);
    else await logIn(codeAsked ? code : "");
  }

  /** Without a code, an account with the second factor gets one by mail. */
  async function logIn(withCode: string, withTotp = "") {
    const body: Record<string, string> = { email, password };
    if (withCode) body.code = withCode;
    if (withTotp) body.totp = withTotp;
    // Past the password, a `401` means it changed or the account went meanwhile, not a wrong code.
    const secondFactor = codeAsked || totpAsked;
    let stale = false;
    await form.run(
      async () => await signIn(await api<Session>("POST", "/auth/login", body)),
      (error) => {
        if (!(error instanceof ApiError && error.status === 401)) return describe(error);
        stale = secondFactor;
        return t(secondFactor ? "login.again" : "login.wrong");
      },
    );
    if (stale) {
      const problem = form.problem;
      startOver();
      form.problem = problem;
    }
    if (form.fields.code === "required") {
      form.fields = {};
      codeAsked = true;
      code = "";
    }
    if (form.fields.totp === "required") {
      form.fields = {};
      totpAsked = true;
      totp = "";
    }
  }

  function startOver() {
    codeAsked = false;
    code = "";
    totpAsked = false;
    totp = "";
    password = "";
    form.fields = {};
    form.problem = null;
  }
</script>

<Solo title={t("login.title")}>
  {#if app.notice}<p class="notice" role="status">{app.notice}</p>{/if}
  {#if totpAsked}
    <p class="notice" role="status">{t("login.totpAsked")}</p>
    <form onsubmit={submit}>
      <Field
        label={t("login.totpCode")}
        bind:value={totp}
        autocomplete="one-time-code"
        spellcheck="false"
        required
        problem={form.field("totp")}
      />
      {#if form.problem}<p class="problem" role="alert">{form.problem}</p>{/if}
      <button class="button" disabled={form.busy}>{t("login.submit")}</button>
    </form>
    <p class="meta" style="margin-top: var(--space-6)">
      <button class="button secondary" type="button" onclick={startOver}>{t("login.startOver")}</button>
    </p>
  {:else if codeAsked}
    <p class="notice" role="status">{t("login.codeSent", { email })}</p>
    <form onsubmit={submit}>
      <Field
        label={t("form.code")}
        bind:value={code}
        inputmode="numeric"
        autocomplete="one-time-code"
        spellcheck="false"
        required
        problem={form.field("code")}
      />
      {#if form.problem}<p class="problem" role="alert">{form.problem}</p>{/if}
      <button class="button" disabled={form.busy}>{t("login.submit")}</button>
    </form>
    <p class="meta" style="margin-top: var(--space-6)">
      {t("login.noCode")}
      <button class="button secondary" type="button" disabled={form.busy} onclick={() => logIn("")}>
        {t("login.resend")}
      </button>
    </p>
    <p class="meta">
      <button class="button secondary" type="button" onclick={startOver}>{t("login.startOver")}</button>
    </p>
  {:else}
    <form onsubmit={submit}>
      <Field
        label={t("form.email")}
        type="email"
        bind:value={email}
        autocomplete="email webauthn"
        required
        problem={form.field("email")}
      />
      <Field
        label={t("form.password")}
        type="password"
        bind:value={password}
        autocomplete="current-password"
        required
        problem={form.field("password")}
      />
      {#if form.problem}<p class="problem" role="alert">{form.problem}</p>{/if}
      <button class="button" disabled={form.busy}>{t("login.submit")}</button>
    </form>
    {#if passkeysWork()}
      <button class="button secondary" type="button" disabled={form.busy} onclick={withPasskey}>
        {t("login.passkey")}
      </button>
    {/if}
    {#if oidcProblem}
      <p class="problem" role="alert">
        {t(["taken", "closed"].includes(oidcProblem) ? (`login.oidc.${oidcProblem}` as Key) : "login.oidc.failed")}
      </p>
    {/if}
    {#each features?.oidc ?? [] as provider (provider)}
      <!-- A navigation, not a call: the server answers with redirects (ADR 0028). -->
      <a class="button secondary" rel="external" href="/api/v1/auth/oidc/{provider}">
        {t("login.oidc.with", { provider })}
      </a>
    {/each}
    {#if features?.mail}
      <p class="meta" style="margin-top: var(--space-6)">
        <a href="/forgot-password">{t("login.forgot")}</a>
      </p>
    {:else if features}
      <p class="meta" style="margin-top: var(--space-6)">
        {t("login.forgotNoMail")}
      </p>
    {/if}
    {#if features?.registration}
      <p class="meta">{t("login.noAccount")} <a href="/register">{t("login.register")}</a></p>
    {/if}
  {/if}
</Solo>
