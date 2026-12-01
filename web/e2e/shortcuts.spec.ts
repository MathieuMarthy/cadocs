// The keyboard shortcuts (step 80): their screen, and each shortcut the shell adds.

import { expect, type Page } from "@playwright/test";

import { asOwner, memberPage, test } from "./fixtures.ts";

const dialog = (page: Page) => page.getByRole("dialog", { name: "keyboard shortcuts" });
const editor = (page: Page) => page.locator("main.page .ProseMirror");
const blur = (page: Page) => page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());

test("the shortcuts screen opens with ? outside text, and each new shortcut works", async ({ page, server }) => {
  const { spaceId } = await server.session();
  const parent = await server.call("POST", `/spaces/${spaceId}/pages`, {});
  const child = await server.call("POST", `/spaces/${spaceId}/pages`, { parent_id: parent.id });
  await asOwner(page, server);
  await page.goto(`${server.url}/?page=${child.id}`);
  await expect(editor(page)).toBeVisible();

  // `?` outside text opens the screen, which lists the shortcuts with their keys.
  await blur(page);
  await page.keyboard.press("?");
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page).getByRole("row", { name: "new page" })).toContainText("CtrlAltN");
  await expect(dialog(page).getByRole("row", { name: "bold" })).toContainText("CtrlB");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();

  // In text, `?` is typed.
  await editor(page).click();
  await page.keyboard.type("why?");
  await expect(editor(page)).toContainText("why?");
  await expect(dialog(page)).toBeHidden();

  // The user menu opens it too.
  await page.getByRole("button", { name: "Ada", exact: true }).click();
  await page.getByRole("menuitem", { name: "keyboard shortcuts" }).click();
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");

  // From the title, to the body.
  await page.getByLabel("page title").click();
  await page.keyboard.press("Control+Alt+e");
  await expect(editor(page)).toBeFocused();

  // The sidebar hides on a wide screen, stays hidden after a reload, and comes back.
  const tree = page.getByRole("navigation", { name: "spaces" });
  await page.keyboard.press("Control+Alt+b");
  await expect(tree).toBeHidden();
  await page.reload();
  await expect(editor(page)).toBeVisible();
  await expect(tree).toBeHidden();
  await page.keyboard.press("Control+Alt+b");
  await expect(tree).toBeVisible();

  // A key held down repeats, which toggles once.
  await page.keyboard.down("Control");
  await page.keyboard.down("Alt");
  await page.keyboard.down("b");
  await page.keyboard.down("b");
  await page.keyboard.up("b");
  await page.keyboard.up("Alt");
  await page.keyboard.up("Control");
  await expect(tree).toBeHidden();
  await page.keyboard.press("Control+Alt+b");
  await expect(tree).toBeVisible();

  // A new page goes beside the open one.
  await page.keyboard.press("Control+Alt+n");
  await expect(page).not.toHaveURL(new RegExp(child.id));
  const created = new URL(page.url()).searchParams.get("page")!;
  expect((await server.call("GET", `/pages/${created}`)).parent_id).toBe(parent.id);

  await page.keyboard.press("Control+Alt+s");
  await expect(page).toHaveURL(`${server.url}/account/profile`);
});

test("a reader's new page shortcut does nothing", async ({ server, browser }) => {
  const { spaceId } = await server.session();
  const open = await server.call("POST", `/spaces/${spaceId}/pages`, {});
  const member = await server.addMember("grace@example.org");
  await server.call("PUT", `/spaces/${spaceId}/grants`, { grants: [{ user_id: member.id, role: "viewer" }] });
  const reader = await memberPage(browser, server, member);
  await reader.goto(`${server.url}/?page=${open.id}`);
  await expect(editor(reader)).toBeVisible();
  const posts: string[] = [];
  reader.on("request", (request) => void (request.method() === "POST" && posts.push(request.url())));

  // Not even a request the server would refuse.
  await reader.keyboard.press("Control+Alt+n");
  await reader.keyboard.press("?");
  await expect(dialog(reader)).toBeVisible();
  await expect(reader).toHaveURL(new RegExp(open.id));
  expect(posts.filter((url) => url.includes("/pages"))).toEqual([]);
});
