/** Who is logged in, for every screen. */

import {
  api,
  ApiError,
  type Session,
  setCsrfToken,
  setUnauthenticatedHandler,
  type User,
} from "./api";
import { navigate } from "./router.svelte";
import { currentLanguage, t, useLanguage } from "./i18n";
import { forgetPlugins, loadUserPlugins } from "./plugins.svelte";

export const app = $state<{
  phase: "loading" | "failed" | "ready";
  session: Session | null;
  setupRequired: boolean;
  /** What the login screen says on arrival. */
  notice: string | null;
  /** The language on screen: `App` draws the screens again when it changes. */
  language: string;
}>({ phase: "loading", session: null, setupRequired: false, notice: null, language: "en" });

/** A catalogue that fails to load leaves the language on screen. */
async function showLanguage(chosen: string | null | undefined) {
  await useLanguage(chosen).catch(() => {});
  app.language = currentLanguage();
}

/**
 * A login waits for the person's language, so the first screen is drawn once. A session read
 * again keeps the language on screen: a change of it would remount the page under the person.
 */
export async function signIn(session: Session) {
  setCsrfToken(session.csrf_token);
  if (!app.session) {
    await showLanguage(session.user.language);
    // After the language, which plugins read when they start.
    await loadUserPlugins();
  }
  app.session = session;
  app.setupRequired = false;
  app.notice = null;
}

/** The session ended on its own: the router sends the person to login, and back here after. */
export function sessionEnded() {
  if (!app.session) return;
  setCsrfToken(null);
  forgetPlugins();
  app.session = null;
  app.notice = t("session.ended");
}

setUnauthenticatedHandler(sessionEnded);

/** The person ended the session: where they were does not matter any more. */
export function signOut(notice: string | null = null, to = "/login") {
  navigate(to);
  setCsrfToken(null);
  forgetPlugins();
  app.session = null;
  app.notice = notice;
}

export async function updateUser(user: User) {
  const before = app.session?.user.language;
  if (app.session) app.session.user = user;
  if (user.language !== before) await showLanguage(user.language);
}

/** Reads the session again, after a change that may have altered it. */
export async function refreshSession() {
  await signIn(await api<Session>("GET", "/session"));
}

/** What a mail relay turns on (ADR 0026). */
export interface MailFeatures {
  /** The instance sends mail: a forgotten password comes back by mail. */
  mail: boolean;
  /** Anyone can make an account. */
  registration: boolean;
  /** The ids of the single sign-on providers (ADR 0028). */
  oidc: string[];
}

/**
 * Read when a screen needs it: a person who logs out reaches login with no new boot. A failed
 * read counts as no mail.
 */
export async function mailFeatures(): Promise<MailFeatures> {
  try {
    const state = await api<{ mail?: boolean; registration?: boolean; oidc?: string[] }>(
      "GET",
      "/auth/setup",
    );
    return {
      mail: state.mail === true,
      registration: state.registration === true,
      oidc: state.oidc ?? [],
    };
  } catch {
    return { mail: false, registration: false, oidc: [] };
  }
}

export async function boot() {
  app.phase = "loading";
  try {
    try {
      await signIn(await api<Session>("GET", "/session"));
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 401) throw error;
      const { required } = await api<{ required: boolean }>("GET", "/auth/setup");
      app.setupRequired = required;
    }
    // With nobody logged in, the browser's language, before anything shows.
    if (!app.session) await showLanguage(null);
    app.phase = "ready";
  } catch {
    app.phase = "failed";
  }
}
