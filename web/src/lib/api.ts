/** REST calls under `/api/v1`, and what `docs/API.md` says about their errors. */

import { t } from "./i18n";

export interface User {
  id: string;
  email: string;
  name: string;
  is_instance_admin: boolean;
  /** A login needs a code by mail after the password (ADR 0026). */
  email_2fa: boolean;
  /** A message by mail tells of the notifications not read yet (step 42). */
  email_notifications: boolean;
  /** A login needs a code from an authenticator app, in place of the one by mail. */
  totp: boolean;
  /** The language of the interface, `null` to follow the browser's. */
  language: string | null;
}

export interface Workspace {
  id: string;
  slug: string;
  name: string;
  role: string;
}

export interface Session {
  user: User;
  workspaces: Workspace[];
  /** Whether `POST /workspaces` lets this user through (ADR 0024). */
  can_create_workspace: boolean;
  csrf_token: string;
}

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

export class ApiError extends Error {
  constructor(
    /** The HTTP status, or 0 when no answer came. */
    readonly status: number,
    readonly code: string,
    message: string,
    readonly fields: Record<string, string> = {},
    readonly retryAfter: number | null = null,
  ) {
    super(message);
  }
}

let csrfToken: string | null = null;
let onUnauthenticated: () => void = () => {};

export function setCsrfToken(token: string | null) {
  csrfToken = token;
}

/** Called when any answer says the session is over, whichever screen asked. */
export function setUnauthenticatedHandler(handler: () => void) {
  onUnauthenticated = handler;
}

async function refusal(response: Response) {
  const body = await response.json().catch(() => null);
  const error = body?.error ?? {};
  const retryAfter = Number(response.headers.get("retry-after")) || null;
  return new ApiError(
    response.status,
    error.code ?? "internal",
    error.message ?? t("error.status", { status: response.status }),
    error.fields ?? {},
    retryAfter,
  );
}

/** A call under `/api/v1` that answered 2xx, or the refusal as an `ApiError`. */
async function call(method: string, path: string, headers: Record<string, string>, body?: BodyInit) {
  if (csrfToken && method !== "GET") headers["x-csrf-token"] = csrfToken;
  let response: Response;
  try {
    response = await fetch(`/api/v1${path}`, { method, headers, body });
  } catch {
    throw new ApiError(0, "unreachable", t("error.unreachable"));
  }
  if (!response.ok) {
    const error = await refusal(response);
    if (error.code === "unauthenticated") onUnauthenticated();
    throw error;
  }
  return response;
}

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["content-type"] = "application/json";
  const response = await call(method, path, headers, body === undefined ? undefined : JSON.stringify(body));
  return (response.status === 204 ? undefined : await response.json()) as T;
}

export interface Attachment {
  id: string;
  file_name: string;
  content_type: string;
  size: number;
}

/** Where an attachment is served, as the server's renderers link to it. */
export const attachmentUrl = (id: string) => `/api/v1/attachments/${encodeURIComponent(id)}`;

/** Sends `file` as the raw body, so the server streams it to disk with no parser in between. */
export async function uploadAttachment(page: string, file: File): Promise<Attachment> {
  const path = `/pages/${encodeURIComponent(page)}/attachments?name=${encodeURIComponent(file.name || "file")}`;
  const headers = { "content-type": file.type || "application/octet-stream" };
  const response = await call("POST", path, headers, file);
  return (await response.json()) as Attachment;
}

/** Where a page downloads as Markdown, or as a zip with its attachments. */
export const exportUrl = (page: string, attachments: boolean) =>
  `/api/v1/pages/${encodeURIComponent(page)}/export?format=md&attachments=${attachments ? 1 : 0}`;

const isZip = (file: File) => /\.zip$/i.test(file.name) || file.type.includes("zip");

/** Imports a Markdown file, or a zip of one with its attachments, as a new page at the root of `space`. */
export async function importPage<T>(space: string, file: File): Promise<T> {
  const path = `/spaces/${encodeURIComponent(space)}/import?name=${encodeURIComponent(file.name)}`;
  const headers = { "content-type": isZip(file) ? "application/zip" : "text/markdown" };
  const response = await call("POST", path, headers, file);
  return (await response.json()) as T;
}

/** A bulk import as `/jobs/{id}` answers it. */
export interface ImportJob {
  id: string;
  status: "running" | "done" | "failed";
  /** How many pages a done one made. */
  pages?: number;
  /** Why a failed one stopped, when the server can say. */
  message?: string;
}

const JOB_POLL_MS = 1000;

/** Installs a plugin version from its zip (ADR 0036). The body is the zip, so the password rides in a header. */
export async function installPlugin(file: File, password: string | null) {
  const headers: Record<string, string> = { "content-type": "application/zip" };
  if (password !== null) headers["x-current-password"] = encodeURIComponent(password);
  await call("POST", "/admin/plugins", headers, file);
}

/** Imports a zip of Markdown files and folders under `parent`, and waits for the job to end. */
export async function bulkImport(space: string, parent: string | null, file: File) {
  const under = parent ? `?parent_id=${encodeURIComponent(parent)}` : "";
  const path = `/spaces/${encodeURIComponent(space)}/bulk-import${under}`;
  const response = await call("POST", path, { "content-type": "application/zip" }, file);
  let job = (await response.json()) as ImportJob;
  while (job.status === "running") {
    await new Promise((done) => setTimeout(done, JOB_POLL_MS));
    try {
      job = await api<ImportJob>("GET", `/jobs/${job.id}`);
    } catch (error) {
      // The job goes on whatever the network does: giving up would invite a second import.
      const passing = error instanceof ApiError && (error.status === 0 || error.status >= 500);
      if (!passing) throw error;
    }
  }
  return job;
}
