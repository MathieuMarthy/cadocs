// The plugin loader (step 87, ADR 0034): user plugins load at boot, and a plugin that fails, at
// import, in its entry function, in a call the API refuses or in `run`, breaks neither the app nor
// the editor. Content plugins draw their blocks while the workspace offers them (step 88). The
// `errors` fixture fails a test on any uncaught error, so each failure is caught.

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { expect, type Page } from "@playwright/test";

import { grant } from "./editing.ts";
import { asOwner, memberPage, test } from "./fixtures.ts";
import { PASSWORD, TestServer } from "./server.ts";
import { zip } from "./zip.ts";

type Files = Record<string, string>;

/** Installs a user plugin in the data folder; the server reads it at its next start. */
function install(server: TestServer, id: string, manifest: object, files: Files) {
  const folder = join(server.dataDir, "plugins", id, "1.0.0");
  mkdirSync(folder, { recursive: true });
  const name = { en: id, fr: id };
  const full = { id, version: "1.0.0", family: "user", api: 1, name, ...manifest };
  writeFileSync(join(folder, "plugin.json"), JSON.stringify(full));
  for (const [path, text] of Object.entries(files)) writeFileSync(join(folder, path), text);
}

const label = (en: string) => JSON.stringify({ en, fr: en });

/** Plugins in `id` order: three fail, one loads, one is off by default. */
async function library(server: TestServer) {
  // Its module throws as it is evaluated.
  install(server, "broken", { js: "index.js", enabled_by_default: true }, {
    "index.js": `throw new Error("broken at import");`,
  });
  // A user plugin may not register a block: what it added before goes too.
  install(server, "greedy", { js: "index.js", enabled_by_default: true }, {
    "index.js": `export default function (cadocs) {
      cadocs.button({ label: ${label("greedy button")}, run() {} });
      cadocs.block({ kind: "board" });
    }`,
  });
  install(server, "helper", { js: "index.js", css: "theme.css", enabled_by_default: true }, {
    "theme.css": `:root { --plugin-helper: loaded; }`,
    "index.js": `export default function (cadocs) {
      cadocs.export({
        label: ${label("export as text")},
        extension: "txt",
        run: (page) => page.title + "|" + cadocs.version + "|" + cadocs.lang + "|" + JSON.stringify(page.doc),
      });
      cadocs.button({ label: ${label("fail on purpose")}, run() { throw new Error("on purpose"); } });
      // The app holds these, however they are written.
      cadocs.shortcut({ keys: "Mod-k", label: ${label("steal search")}, run() {} });
      cadocs.shortcut({ keys: "Alt-Mod-n", label: ${label("steal new page")}, run() {} });
      cadocs.shortcut({ keys: "Mod-Alt-3", label: ${label("steal heading")}, run() {} });
      cadocs.shortcut({
        keys: "Shift-Mod-Y",
        label: ${label("mark the page")},
        run(page) { document.documentElement.dataset.marked = page.id; },
      });
    }`,
  });
  // The API is for the entry function only: a call after it returned throws.
  install(server, "late", { js: "index.js", enabled_by_default: true }, {
    "index.js": `export default async function (cadocs) {
      await null;
      cadocs.button({ label: ${label("late button")}, run() {} });
    }`,
  });
  install(server, "off", { css: "theme.css" }, { "theme.css": `:root { --plugin-off: loaded; }` });
  await server.restart();
}

const token = (page: Page, name: string) =>
  page.evaluate((name) => getComputedStyle(document.documentElement).getPropertyValue(name), name);
const editor = (page: Page) => page.locator("main.page .ProseMirror");
const commands = (page: Page) => page.getByRole("listbox", { name: "commands" });
const menu = (page: Page) =>
  page.getByRole("banner").getByRole("button", { name: /^more actions for / });

test("failing user plugins break neither the app nor the editor, and a working one runs", async ({
  page,
  server,
}) => {
  await library(server);
  const id = await server.page("plugins");
  await asOwner(page, server);
  const warnings: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "warning") warnings.push(message.text());
  });
  await page.goto(`${server.url}/?page=${id}`);

  // The editor works.
  await editor(page).click();
  await page.keyboard.type("still typing");
  await expect(editor(page)).toContainText("still typing");

  // The theme loaded, the plugin off by default did not.
  expect(await token(page, "--plugin-helper")).toBe("loaded");
  expect(await token(page, "--plugin-off")).toBe("");

  // Only the working plugin's entries show.
  await menu(page).click();
  await expect(page.getByRole("menuitem", { name: "export as text" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "fail on purpose" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "greedy button" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "late button" })).toHaveCount(0);

  // An export saves what `run` returns, named after the page.
  const download = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "export as text" }).click();
  const saved = await download;
  expect(saved.suggestedFilename()).toBe("untitled.txt");
  const text = await (await saved.createReadStream()).toArray();
  expect(Buffer.concat(text).toString()).toMatch(/^untitled\|1\|en\|\{"type":"doc".*still typing/);

  // A `run` that throws shows a notice.
  await menu(page).click();
  await page.getByRole("menuitem", { name: "fail on purpose" }).click();
  await expect(page.getByText("the plugin helper ran into an error")).toBeVisible();

  // Its shortcut runs on the open page; the one the app holds stays the app's.
  await editor(page).click();
  await page.keyboard.press("Control+Shift+y");
  await expect(page.locator("html")).toHaveAttribute("data-marked", id);
  for (const keys of ["Mod-k", "Mod-Alt-n", "Mod-Alt-3"]) {
    expect(warnings.some((text) => text.includes(`${keys} is already taken`)), keys).toBe(true);
  }

  // The shortcuts screen lists it with the editor's.
  await page.getByRole("button", { name: "Ada", exact: true }).click();
  await page.getByRole("menuitem", { name: "keyboard shortcuts" }).click();
  const shortcuts = page.getByRole("dialog", { name: "keyboard shortcuts" });
  await expect(shortcuts.getByRole("row", { name: "mark the page" })).toContainText("CtrlShiftY");
  await expect(shortcuts.getByRole("row", { name: /^steal/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(shortcuts).toBeHidden();
  // The shell hears the dialog close a moment after it hides.
  await expect(async () => {
    await page.keyboard.press("Control+k");
    await expect(page).toHaveURL(/\/search$/, { timeout: 1000 });
  }).toPass();
});

test("a plugin written for another API version is not loaded", async ({ page, server }) => {
  await library(server);
  const id = await server.page("plugins");
  await asOwner(page, server);
  // As a tab of an older release would get it from a newer server.
  await page.route("**/api/v1/me/plugins", async (route) => {
    const answer = await route.fetch();
    const { plugins } = await answer.json();
    for (const plugin of plugins) plugin.api = 2;
    await route.fulfill({ response: answer, json: { plugins } });
  });
  await page.goto(`${server.url}/?page=${id}`);
  await expect(editor(page)).toBeVisible();
  await menu(page).click();
  await expect(page.getByRole("menuitem", { name: "print" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "export as text" })).toHaveCount(0);
  expect(await token(page, "--plugin-helper")).toBe("");
});

test("statuses show in the top bar, follow the page, and one that throws breaks nothing", async ({
  page,
  server,
}) => {
  // Loaded in `id` order: `a-letters` first, then `b-noisy`, whose first status always throws.
  install(server, "a-letters", { js: "index.js", enabled_by_default: true }, {
    "index.js": `const text = (node) => node.text ?? (node.content ?? []).map(text).join("");
    export default function (cadocs) {
      cadocs.status({ render: (page) => page.title + ": " + text(page.doc).length + " letters" });
    }`,
  });
  install(server, "b-noisy", { js: "index.js", enabled_by_default: true }, {
    "index.js": `export default function (cadocs) {
      cadocs.status({ render() { throw new Error("noisy on purpose"); } });
      cadocs.status({ render: () => "<b>noisy</b>" });
    }`,
  });
  await server.restart();
  const id = await server.page("plugins");
  await asOwner(page, server);
  const failures: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error" && message.text().includes("b-noisy")) failures.push(message.text());
  });
  await page.goto(`${server.url}/?page=${id}`);
  const statuses = page.getByRole("banner").locator(".plugin-status");

  // In load order, as plain text, the one that throws showing nothing.
  await expect(statuses).toHaveText(["untitled: 0 letters", "<b>noisy</b>"]);
  await editor(page).click();
  await page.keyboard.type("abc");
  await expect(editor(page)).toContainText("abc");
  await expect(statuses.first()).toHaveText("untitled: 3 letters");
  await page.getByRole("textbox", { name: "page title" }).fill("Notes");
  await expect(statuses.first()).toHaveText("Notes: 3 letters");
  await editor(page).click();
  await page.keyboard.type("de");
  await expect(statuses.first()).toHaveText("Notes: 5 letters");
  // Logged once, however often it ran.
  expect(failures).toHaveLength(1);
});

/**
 * Picks the one slash command `query` finds. Content plugins load with the workspace, after the
 * editor, and the menu reads its list as it is typed: a query typed sooner is typed again.
 */
async function insert(page: Page, query: string) {
  await expect(async () => {
    await page.keyboard.type(`/${query}`);
    try {
      await expect(commands(page).getByRole("option")).toHaveCount(1, { timeout: 1000 });
    } catch (error) {
      for (const _ of `/${query}`) await page.keyboard.press("Backspace");
      throw error;
    }
  }).toPass();
  await page.keyboard.press("Enter");
  await expect(commands(page)).toHaveCount(0);
}

/**
 * Puts the caret at the start or end of the paragraph showing `text`, and types. After a block
 * was selected, ProseMirror reads the click's caret a moment later: a key pressed sooner would
 * act on the block.
 */
async function typeAt(page: Page, text: string, key: "Home" | "End", typed = "") {
  await editor(page).locator("p", { hasText: text }).click();
  await expect(editor(page)).not.toHaveClass(/ProseMirror-hideselection/);
  await page.keyboard.press(key);
  await page.keyboard.type(typed);
}

/** A content plugin whose view writes. */
function installCounter(server: TestServer) {
  install(server, "counter", { family: "content", js: "index.js", kinds: ["clicks"], enabled_by_default: true }, {
    "index.js": `export default function (cadocs) {
      cadocs.block({
        kind: "clicks",
        label: ${label("click counter")},
        keywords: ["tally"],
        create: () => ({ data: { n: 0 }, text: "0 clicks" }),
        view({ dom, data, editable, set }) {
          let n = data.n;
          const button = document.createElement("button");
          const draw = () => (button.textContent = "count: " + n);
          draw();
          button.disabled = !editable;
          button.onclick = () => set({ n: n + 1 }, n + 1 + " clicks");
          dom.append(button);
          return { update(next) { n = next.n; draw(); } };
        },
      });
    }`,
  });
}

/** Content plugins: a counter whose view writes, one whose view throws, and one that migrates. */
async function contentLibrary(server: TestServer) {
  installCounter(server);
  install(server, "faulty", { family: "content", js: "index.js", kinds: ["oops"], enabled_by_default: true }, {
    "index.js": `export default function (cadocs) {
      cadocs.block({
        kind: "oops",
        label: ${label("faulty block")},
        create: () => ({ data: null, text: "faulty fallback" }),
        view() { throw new Error("view on purpose"); },
      });
    }`,
  });
  // Its view brings old data up to date at once, with `set`.
  install(server, "migrate", { family: "content", js: "index.js", kinds: ["old"], enabled_by_default: true }, {
    "index.js": `export default function (cadocs) {
      cadocs.block({
        kind: "old",
        label: ${label("migrated block")},
        create: () => ({ data: { v: 1 }, text: "v1" }),
        view({ dom, data, editable, set }) {
          dom.textContent = "version " + data.v;
          if (editable && data.v === 1) set({ v: 2 }, "v2");
          return { update(next) { dom.textContent = "version " + next.v; } };
        },
      });
    }`,
  });
  await server.restart();
  const { workspaceId } = await server.session();
  for (const id of ["counter", "faulty", "migrate"]) await server.call("PUT", `/workspaces/${workspaceId}/plugins/${id}`);
  return workspaceId;
}

/** A revision a second after typing stops, so the history shows the blocks soon. */
const quickRevisions = test.extend({
  server: async ({}, use) => {
    const server = await TestServer.start({ CADOCS_REVISION_PAUSE_SECS: "1", CADOCS_REVISION_MAX_SECS: "60" });
    await use(server);
    await server.dispose();
  },
});

quickRevisions("a content block shows while offered, and stays intact once withdrawn", async ({ page, server, browser }) => {
  const workspace = await contentLibrary(server);
  const id = await server.page("blocks");
  await asOwner(page, server);
  await page.goto(`${server.url}/?page=${id}`);

  // Inserted from the slash menu on the empty line, then written by its own view.
  await editor(page).click();
  await page.keyboard.type("first");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.keyboard.type("last");
  await editor(page).locator("p").nth(1).click();
  await insert(page, "click");
  const counter = editor(page).getByRole("button", { name: /^count: / });
  await expect(counter).toHaveText("count: 0");
  await counter.click();
  await counter.click();
  await expect(counter).toHaveText("count: 2");

  // A view that throws shows the block's text, and the editor still works.
  await typeAt(page, "last", "Home");
  await insert(page, "faulty");
  await expect(editor(page).locator(".plugin-fallback")).toHaveText("faulty fallback");
  await typeAt(page, "last", "End", " line");
  await expect(editor(page)).toContainText("last line");

  // A `set` made while the view is made reaches the stored document.
  await typeAt(page, "first", "End");
  await page.keyboard.press("Enter");
  await insert(page, "migrated");
  await expect(editor(page).getByText("version 2")).toBeVisible();

  // A revision shows the view, read-only.
  await expect(async () => {
    const { items } = await server.call("GET", `/pages/${id}/revisions`);
    expect(items.length).toBeGreaterThan(0);
    const latest = await server.call("GET", `/pages/${id}/revisions/${items[0].number}`);
    expect(latest.html).toContain("last line");
    expect(latest.html).toContain(`data-plugin-data="{&quot;v&quot;:2}">v2</div>`);
  }).toPass({ timeout: 20_000 });
  await page.goto(`${server.url}/?page=${id}&history`);
  const revision = page.locator(".revision-content");
  await expect(revision.getByRole("button", { name: "count: 2" })).toBeDisabled();
  await expect(revision.locator(".plugin-fallback")).toHaveText("faulty fallback");

  // A reader sees it, read-only.
  const member = await server.addMember("grace@example.org");
  await grant(server, member, "viewer");
  const reader = await memberPage(browser, server, member);
  await reader.goto(`${server.url}/?page=${id}`);
  await expect(editor(reader).getByRole("button", { name: "count: 2" })).toBeDisabled();

  // A duplicate carries the block.
  const copy = await server.call("POST", `/pages/${id}/duplicate`, {});
  await page.goto(`${server.url}/?page=${copy.id}`);
  await expect(editor(page).getByRole("button", { name: "count: 2" })).toBeEnabled();

  // Withdrawn: open tabs show the text at once, without a reload.
  await server.call("DELETE", `/workspaces/${workspace}/plugins/counter`);
  await expect(editor(page).locator(".plugin-fallback").first()).toHaveText("2 clicks");
  await expect(editor(reader).locator(".plugin-fallback").first()).toHaveText("2 clicks");
  await typeAt(page, "last line", "End", ", still typing");
  await expect(editor(page)).toContainText("last line, still typing");

  // Offered again, the block comes back as it was, from what the server kept, even when its
  // plugin loads after the workspace listed its plugins twice: at start, then once the events
  // socket opens, here late enough for the first list to be in.
  await server.call("PUT", `/workspaces/${workspace}/plugins/counter`);
  const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
  await page.routeWebSocket("**/ws/events**", async (socket) => {
    await wait(700);
    socket.connectToServer();
  });
  await page.route("**/plugins/counter/1.0.0/index.js", async (route) => {
    await wait(2000);
    await route.continue();
  });
  await page.goto(`${server.url}/?page=${id}`);
  await expect(editor(page).getByRole("button", { name: "count: 2" })).toBeEnabled();

  // A member who turns it off no longer finds it in the slash menu, but still sees its blocks.
  await server.call("PUT", `/workspaces/${workspace}/plugins/counter/me`, { enabled: false });
  await page.reload();
  await expect(editor(page).getByRole("button", { name: "count: 2" })).toBeVisible();
  await typeAt(page, "last line", "End");
  await page.keyboard.press("Enter");
  await page.keyboard.type("/tally");
  await expect(commands(page).getByRole("option")).toHaveCount(0);
});

test("a block whose plugin is no longer installed shows its text and stays intact", async ({ page, server }) => {
  await contentLibrary(server);
  const id = await server.page("missing");
  await asOwner(page, server);
  await page.goto(`${server.url}/?page=${id}`);
  await editor(page).click();
  await page.keyboard.type("first");
  await page.keyboard.press("Enter");
  await insert(page, "click");
  const counter = editor(page).getByRole("button", { name: /^count: / });
  await counter.click();
  await expect(counter).toHaveText("count: 1");

  // The operator removes it from the disk: the block shows its text, and the page still edits.
  rmSync(join(server.dataDir, "plugins", "counter"), { recursive: true });
  await server.restart();
  await page.reload();
  await expect(editor(page).locator(".plugin-fallback")).toHaveText("1 clicks");
  await typeAt(page, "first", "End", " kept");
  await expect(editor(page)).toContainText("first kept");

  // Installed again, the workspace still offers it, and the block comes back with its data.
  installCounter(server);
  await server.restart();
  await page.reload();
  await expect(editor(page).getByRole("button", { name: "count: 1" })).toBeEnabled();
  await expect(editor(page)).toContainText("first kept");
});

// The built-in plugins are the fixtures of this walk: what the binary ships is what it tests.
test("the screens list, offer and enable the built-in plugins", async ({ page, server, browser }) => {
  const id = await server.page("plugins");
  await asOwner(page, server);

  // The instance admin sees both families, with their version.
  await page.goto(`${server.url}/admin`);
  const installed = page.getByRole("region", { name: "plugins" });
  const item = (name: string) => installed.getByRole("listitem").filter({ hasText: name });
  await expect(installed.locator("li.record")).toHaveCount(3);
  await expect(item("sepia theme")).toContainText("1.0.0");
  await expect(item("sepia theme")).toContainText("user");
  await expect(item("plain text export")).toContainText("user");
  await expect(item("progress bar")).toContainText("content");
  // Each shows what it does, and the guide's catalogue is one link away.
  await expect(item("plain text export")).toContainText("from its more actions menu");
  const catalogue = installed.getByRole("link", { name: "official plugins" });
  await expect(catalogue).toHaveAttribute("href", "https://mathieumarthy.github.io/cadocs/configure/catalogue");
  // Uploads are off: the screen names the variable, and takes no file.
  await expect(installed).toContainText("CADOCS_PLUGIN_UPLOAD=true");
  await expect(installed.getByLabel("pick a zip")).toHaveCount(0);
  await expect(item("progress bar").getByRole("button", { name: /^remove/ })).toHaveCount(0);

  // User plugins, off by default, apply once enabled and the app loads again.
  await page.goto(`${server.url}/account/plugins`);
  expect(await token(page, "--bg")).not.toContain("#f4ecd8");
  await expect(page.getByRole("listitem").filter({ hasText: "sepia theme" })).toContainText("Warm tones");
  for (const name of ["sepia theme", "plain text export"]) {
    const use = page.getByRole("checkbox", { name: `use ${name}` });
    await expect(use).not.toBeChecked();
    await use.check();
    await expect(use).toBeChecked();
  }
  await page.reload();
  await expect(page.getByRole("checkbox", { name: "use sepia theme" })).toBeChecked();
  expect(await token(page, "--bg")).toContain("#f4ecd8");

  // Not offered yet: a member sees nothing, the slash menu has no block.
  const member = await server.addMember("grace@example.org");
  await grant(server, member, "editor");
  const other = await memberPage(browser, server, member);
  await other.goto(`${server.url}/w/tests/settings`);
  await expect(other.getByRole("region", { name: "plugins" })).toContainText("no content plugin is offered");

  // The workspace admin offers it; it is in their slash menu by default.
  await page.goto(`${server.url}/w/tests/settings`);
  const offer = page.getByRole("checkbox", { name: "offer progress bar" });
  await expect(offer).not.toBeChecked();
  await expect(page.getByRole("checkbox", { name: "progress bar in my slash menu" })).toHaveCount(0);
  await offer.check();
  const mine = page.getByRole("checkbox", { name: "progress bar in my slash menu" });
  await expect(mine).toBeChecked();
  await page.goto(`${server.url}/?page=${id}`);
  await editor(page).click();
  await page.keyboard.type("intro");
  await page.keyboard.press("Enter");
  await insert(page, "progress");
  const slider = editor(page).getByRole("slider", { name: "progress" });
  await expect(slider).toHaveValue("0");
  await slider.fill("40");
  await expect(editor(page).locator(".progress-block output")).toHaveText("40%");

  // The export saves the block's text.
  await menu(page).click();
  const download = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "export as plain text" }).click();
  const saved = await download;
  expect(saved.suggestedFilename()).toBe("untitled.txt");
  const text = Buffer.concat(await (await saved.createReadStream()).toArray()).toString();
  expect(text).toBe("untitled\n\nintro\nprogress: 40%\n");

  // A member sees only the offered one and their own choice; turned off, it leaves their menu.
  await other.reload();
  await expect(other.getByRole("checkbox", { name: "offer progress bar" })).toHaveCount(0);
  await other.getByRole("checkbox", { name: "progress bar in my slash menu" }).uncheck();
  await expect(other.getByRole("checkbox", { name: "progress bar in my slash menu" })).not.toBeChecked();
  await other.goto(`${server.url}/?page=${id}`);
  await expect(editor(other).getByRole("slider", { name: "progress" })).toHaveValue("40");
  await typeAt(other, "intro", "End");
  await other.keyboard.press("Enter");
  await other.keyboard.type("/progress");
  await expect(commands(other).getByRole("option")).toHaveCount(0);

  // Withdrawn, the admin's own choice goes with it, and the block shows its text.
  await page.goto(`${server.url}/w/tests/settings`);
  await page.getByRole("checkbox", { name: "offer progress bar" }).uncheck();
  await expect(page.getByRole("checkbox", { name: "progress bar in my slash menu" })).toHaveCount(0);
  await expect(editor(other).locator(".plugin-fallback")).toHaveText("progress: 40%");
  await other.goto(`${server.url}/w/tests/settings`);
  await expect(other.getByRole("region", { name: "plugins" })).toContainText("no content plugin is offered");
});

test("the account's plugin list that fails to load says so once", async ({ page, server }) => {
  await asOwner(page, server);
  let asked = 0;
  await page.route("**/api/v1/me/plugins", async (route) => {
    asked += 1;
    await route.fulfill({ status: 503, json: { error: { code: "unavailable", message: "down" } } });
  });
  await page.goto(`${server.url}/account/plugins`);
  await expect(page.getByRole("region", { name: "plugins" }).getByRole("alert")).toBeVisible();
  await page.waitForTimeout(1000);
  // Once at boot, once for the screen.
  expect(asked).toBeLessThanOrEqual(2);
});

/** A server that takes plugin uploads (ADR 0036). */
const uploads = test.extend({
  server: async ({}, use) => {
    const server = await TestServer.start({ CADOCS_PLUGIN_UPLOAD: "true" });
    await use(server);
    await server.dispose();
  },
});

uploads("a higher version uploaded from the admin screen serves without a restart, and goes", async ({
  page,
  server,
}) => {
  const { workspaceId } = await server.session();
  await server.call("PUT", `/workspaces/${workspaceId}/plugins/progress`);
  const id = await server.page("plugins");
  await asOwner(page, server);
  await page.goto(`${server.url}/?page=${id}`);
  await editor(page).click();
  await insert(page, "progress");
  await expect(editor(page).getByRole("slider", { name: "progress" })).toBeVisible();

  // Its own view says which version draws it.
  const manifest = {
    id: "progress",
    version: "1.1.0",
    family: "content",
    api: 1,
    name: { en: "progress bar", fr: "barre d'avancement" },
    js: "index.js",
    css: "style.css",
    kinds: ["bar"],
    enabled_by_default: true,
  };
  const archive = zip({
    "progress-1.1.0/plugin.json": JSON.stringify(manifest),
    "progress-1.1.0/index.js": `export default function (cadocs) {
      cadocs.block({
        kind: "bar",
        label: ${label("progress bar")},
        create: () => ({ data: { value: 0 }, text: "progress: 0%" }),
        view({ dom }) { dom.textContent = "progress 1.1.0"; },
      });
    }`,
    "progress-1.1.0/style.css": "",
    "progress-1.1.0/README.md": "left out",
  });
  const file = { name: "progress-1.1.0.zip", mimeType: "application/zip", buffer: archive };

  await page.goto(`${server.url}/admin`);
  const installed = page.getByRole("region", { name: "plugins" });
  const item = (name: string) => installed.getByRole("listitem").filter({ hasText: name });
  await expect(installed).not.toContainText("CADOCS_PLUGIN_UPLOAD");
  await expect(installed.getByRole("link", { name: "official plugins" })).toBeVisible();

  // Picked with the button: the password is asked, and a wrong one refused.
  await installed.getByLabel("pick a zip").setInputFiles(file);
  const password = installed.getByLabel("current password");
  await password.fill("not the password");
  await installed.getByRole("button", { name: "install", exact: true }).click();
  await expect(installed.getByRole("alert")).toHaveText("wrong");
  // While it runs, the prompt cannot be cancelled nor replaced by another zip.
  let release = () => {};
  const held = new Promise<void>((done) => (release = done));
  await page.route("**/api/v1/admin/plugins", async (route) => {
    if (route.request().method() === "POST") await held;
    await route.fallback();
  });
  await password.fill(PASSWORD);
  await installed.getByRole("button", { name: "install", exact: true }).click();
  await expect(installed.getByRole("button", { name: "cancel" })).toBeDisabled();
  await expect(installed.getByLabel("pick a zip")).toBeDisabled();
  release();
  await page.unroute("**/api/v1/admin/plugins");
  await expect(password).toBeHidden();
  const progress = item("progress bar").first();
  await expect(progress).toContainText("progress 1.1.0");
  await expect(progress.getByRole("listitem")).toHaveText([/^1\.1\.0/, /^1\.0\.0\s*built-in/]);

  // Dropped again, it is refused with the rule it broke, and nothing changes.
  const dataTransfer = await page.evaluateHandle((bytes) => {
    const transfer = new DataTransfer();
    const zipped = new File([new Uint8Array(bytes)], "progress-1.1.0.zip", { type: "application/zip" });
    transfer.items.add(zipped);
    return transfer;
  }, [...archive]);
  await installed.getByText("drop the zip of a plugin version here").dispatchEvent("drop", { dataTransfer });
  await password.fill(PASSWORD);
  await installed.getByRole("button", { name: "install", exact: true }).click();
  await expect(installed.getByRole("alert")).toContainText("this version is already installed");

  // A new tab gets the new version, with no restart.
  const tab = await page.context().newPage();
  await tab.goto(`${server.url}/?page=${id}`);
  await expect(editor(tab)).toContainText("progress 1.1.0");
  await tab.close();

  // Removed, the built-in version serves again.
  await installed.getByRole("button", { name: "cancel" }).click();
  await progress.getByRole("button", { name: "remove progress 1.1.0" }).click();
  await password.fill(PASSWORD);
  await installed.getByRole("button", { name: "remove", exact: true }).click();
  await expect(password).toBeHidden();
  await expect(progress).toContainText("progress 1.0.0");
  await expect(progress.getByRole("listitem")).toHaveCount(1);
  const again = await page.context().newPage();
  await again.goto(`${server.url}/?page=${id}`);
  await expect(editor(again).getByRole("slider", { name: "progress" })).toBeVisible();
  await expect(editor(again)).not.toContainText("progress 1.1.0");
});

uploads("a zip over the limit is refused with the plugin's limit", async ({ page, server }) => {
  await asOwner(page, server);
  await page.goto(`${server.url}/admin`);
  const installed = page.getByRole("region", { name: "plugins" });
  const buffer = Buffer.alloc(10 * 1024 * 1024 + 1);
  await installed.getByLabel("pick a zip").setInputFiles({ name: "big.zip", mimeType: "application/zip", buffer });
  await installed.getByLabel("current password").fill(PASSWORD);
  await installed.getByRole("button", { name: "install", exact: true }).click();
  await expect(installed.getByRole("alert")).toHaveText("the zip is over 10 MiB, the most a plugin may weigh");
});

uploads("a zip of the guide's catalogue installs from the admin screen and runs", async ({ page, server }) => {
  // The guide's own script makes the zips its catalogue page serves (step U6).
  const guide = resolve(import.meta.dirname, "../../guide");
  execFileSync(process.execPath, [join(guide, "scripts/catalogue.ts")]);
  const rows = JSON.parse(readFileSync(join(guide, ".vitepress/catalogue.json"), "utf8"));
  const { zip: name } = rows.find((row: { id: string }) => row.id === "word-count");
  const buffer = readFileSync(join(guide, "public/plugins", name));
  const id = await server.page("plugins");
  await asOwner(page, server);

  await page.goto(`${server.url}/admin`);
  const installed = page.getByRole("region", { name: "plugins" });
  await installed.getByLabel("pick a zip").setInputFiles({ name, mimeType: "application/zip", buffer });
  await installed.getByLabel("current password").fill(PASSWORD);
  await installed.getByRole("button", { name: "install", exact: true }).click();
  await expect(installed.getByRole("listitem").filter({ hasText: "word count" }).first()).toContainText("1.1.0");

  await page.goto(`${server.url}/account/plugins`);
  await page.getByRole("checkbox", { name: "use word count" }).check();
  await page.goto(`${server.url}/?page=${id}`);
  const count = page.getByRole("banner").locator(".plugin-status");
  await expect(count).toHaveText("0 words");
  await editor(page).click();
  await page.keyboard.type("One");
  await expect(count).toHaveText("1 word");
  await page.keyboard.type(" two three four five");
  await expect(count).toHaveText("5 words");
});
