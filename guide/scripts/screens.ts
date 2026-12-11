// Captures the guide's screenshots from the release binary (step G3): a temporary server, a
// workspace seeded over the API, then each screen of `screens` in light and dark, written to
// `public/screens/<name>-<theme>.png`. Run it after the release build, never beside an e2e run.

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";

import type { Page } from "@playwright/test";

import { PASSWORD, TestServer } from "../../web/e2e/server.ts";

// Playwright comes from web's install, which the e2e tests need anyway.
const web = resolve(import.meta.dirname, "../../web");
const { chromium } = createRequire(`${web}/package.json`)("@playwright/test");
const out = resolve(import.meta.dirname, "../public/screens");

const WELCOME = `# Welcome

This space holds what the team needs on its first day.

## Before you start

- [x] Get an account from your workspace admin
- [x] Set your language and theme in your account
- [ ] Read the release checklist

## Who to ask

| Topic | Person |
| --- | --- |
| Access | Ada |
| Releases | Grace |

\`\`\`sh
docker compose up -d
\`\`\`
`;

const ARCHITECTURE = `# Architecture

How a change reaches the others.

\`\`\`mermaid
graph LR
  Browser --> Server --> Database
\`\`\`

The time a sync takes:

\`\`\`math
t = \\frac{n}{r}
\`\`\`
`;

// Uploads on, for the admin's plugins screens.
const server = await TestServer.start({ CADOCS_PLUGIN_UPLOAD: "true" });
try {
  const { token, csrf, spaceId, workspaceId } = await server.session();
  await server.call("PATCH", `/workspaces/${workspaceId}`, { name: "Acme" });
  await server.call("PATCH", `/spaces/${spaceId}`, { name: "Handbook" });
  /** A page from Markdown, through the same import the interface offers. */
  const markdown = async (text: string, parent?: string) => {
    const query = parent ? `?parent_id=${parent}` : "";
    const response = await fetch(`${server.url}/api/v1/spaces/${spaceId}/import${query}`, {
      method: "POST",
      headers: { "content-type": "text/markdown", cookie: `session=${token}`, "x-csrf-token": csrf },
      body: text,
    });
    if (!response.ok) throw new Error(`import: ${response.status} ${await response.text()}`);
    return (await response.json()).id as string;
  };
  const welcome = await markdown(WELCOME);
  await markdown("# Release checklist\n\nWhat to check before a tag.\n", welcome);
  await markdown("# Tools\n\nWhere each tool lives.\n", welcome);
  const architecture = await markdown(ARCHITECTURE, welcome);
  await markdown("# Meeting notes\n\nOne page per week.\n");

  // People for the settings screens: Grace in a group that writes, Linus left to the default role.
  const grace = await server.addMember("grace@example.org");
  const linus = new URL(await server.invite("linus@example.org")).pathname.split("/").pop();
  const accepted = await fetch(`${server.url}/api/v1/invitations/${linus}/accept`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ name: "Linus", password: PASSWORD }),
  });
  if (!accepted.ok) throw new Error(`accept: ${accepted.status} ${await accepted.text()}`);
  await server.invite("margaret@example.org");
  const writers = await server.call("POST", `/workspaces/${workspaceId}/groups`, { name: "Writers" });
  await server.call("PUT", `/groups/${writers.id}/members/${grace.id}`);
  await server.call("PATCH", `/spaces/${spaceId}`, { default_role: "viewer" });
  await server.call("PUT", `/spaces/${spaceId}/grants`, { grants: [{ group_id: writers.id, role: "editor" }] });
  // A thread on the whole of Architecture, which Grace answers.
  const thread = await server.call("POST", `/pages/${architecture}/comments`, {
    body: `Should the diagram show the search index too? <user:${grace.id}>`,
  });
  const graceCsrf = (await (await fetch(`${server.url}/api/v1/session`, { headers: { cookie: `session=${grace.token}` } })).json()).csrf_token;
  const replied = await fetch(`${server.url}/api/v1/pages/${architecture}/comments`, {
    method: "POST",
    headers: { "content-type": "application/json", cookie: `session=${grace.token}`, "x-csrf-token": graceCsrf },
    body: JSON.stringify({ body: "Yes, beside the database.", parent_id: thread.id }),
  });
  if (!replied.ok) throw new Error(`reply: ${replied.status} ${await replied.text()}`);
  const { slug } = await server.call("GET", `/workspaces/${workspaceId}`);
  const { slug: spaceSlug } = await server.call("GET", `/spaces/${spaceId}`);
  // The catalogue's word-count zip, as the guide's build makes it.
  const guide = resolve(import.meta.dirname, "..");
  execFileSync(process.execPath, [join(guide, "scripts/catalogue.ts")]);
  const rows = JSON.parse(readFileSync(join(guide, ".vitepress/catalogue.json"), "utf8"));
  const wordCount = join(guide, "public/plugins", rows.find((row: { id: string }) => row.id === "word-count").zip);

  /** Scrolls a section's heading to the top, so the screen shows that section. */
  const scrollTo = (page: Page, name: string) =>
    page.getByRole("heading", { name, exact: true }).evaluate((heading) => heading.scrollIntoView());

  /** Each screen opens itself and waits until it is what the guide shows. */
  const screens: Record<string, (page: Page) => Promise<void>> = {
    page: async (page) => {
      await page.goto(`${server.url}/?page=${welcome}`);
      await page.getByRole("navigation", { name: "spaces" }).getByText("Meeting notes").waitFor();
      await page.locator(".tiptap table").waitFor();
    },
    "workspace-members": async (page) => {
      await page.goto(`${server.url}/w/${slug}/settings`);
      await page.getByText("margaret@example.org").waitFor();
      await scrollTo(page, "members");
    },
    "space-access": async (page) => {
      await page.goto(`${server.url}/w/${slug}/settings/${spaceSlug}`);
      await page.getByText("editor through Writers").waitFor();
      await scrollTo(page, "access");
    },
    "slash-menu": async (page) => {
      await page.goto(`${server.url}/?page=${architecture}`);
      await page.getByText("synced").waitFor();
      await page.locator(".tiptap").getByText("How a change reaches the others.").click();
      await page.keyboard.press("End");
      await page.keyboard.press("Enter");
      await page.keyboard.type("/");
      await page.getByRole("listbox", { name: "commands" }).waitFor();
    },
    "math-diagram": async (page) => {
      // Takes back the line the slash menu left.
      await page.keyboard.press("Escape");
      await page.keyboard.press("Backspace");
      await page.keyboard.press("Backspace");
      await page.locator(".tiptap").getByText("How a change reaches the others.").click();
      await page.locator(".code-preview svg").waitFor();
      await page.locator(".code-preview .katex-display").waitFor();
    },
    comments: async (page) => {
      await page.locator(".comments-toggle").click();
      await page.getByText("Yes, beside the database.").waitFor();
    },
    "plugin-install": async (page) => {
      // The other theme's run installed it: take it back, so the prompt shows on the list before.
      const { plugins } = await server.call("GET", "/admin/plugins");
      if (plugins.some((plugin: { id: string }) => plugin.id === "word-count")) {
        await server.call("DELETE", "/admin/plugins/word-count/1.0.0", { current_password: PASSWORD });
      }
      await page.goto(`${server.url}/admin`);
      const section = page.getByRole("region", { name: "plugins" });
      await section.getByLabel("pick a zip").setInputFiles(wordCount);
      await section.getByLabel("current password").fill(PASSWORD);
      await scrollTo(page, "plugins");
    },
    "plugin-versions": async (page) => {
      const section = page.getByRole("region", { name: "plugins" });
      await section.getByRole("button", { name: "install", exact: true }).click();
      await section.getByLabel("current password").waitFor({ state: "hidden" });
      await section.getByRole("button", { name: "remove word-count 1.0.0" }).waitFor();
      await scrollTo(page, "plugins");
    },
  };

  mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
  try {
    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({
        viewport: { width: 1280, height: 800 },
        deviceScaleFactor: 2,
        locale: "en-US",
        colorScheme: theme,
      });
      await context.addCookies([{ name: "session", value: token, url: server.url }]);
      const page = await context.newPage();
      for (const [name, open] of Object.entries(screens)) {
        await open(page);
        await page.screenshot({ path: `${out}/${name}-${theme}.png` });
        console.log(`screens/${name}-${theme}.png`);
      }
      await context.close();
    }
  } finally {
    await browser.close();
  }
} finally {
  await server.dispose();
}
