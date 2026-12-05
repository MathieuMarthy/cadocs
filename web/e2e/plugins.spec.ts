// The plugin loader (step 87, ADR 0034): user plugins load at boot, and a plugin that fails, at
// import, in its entry function, in a call the API refuses or in `run`, breaks neither the app nor
// the editor. The `errors` fixture fails a test on any uncaught error, so each failure is caught.

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { expect, type Page } from "@playwright/test";

import { asOwner, test } from "./fixtures.ts";
import type { TestServer } from "./server.ts";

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
