<script lang="ts" module>
  /** A breadcrumb segment above the title: a link when it leads somewhere. */
  export interface Crumb {
    label: string;
    href?: string;
  }

  /** Where the tree was scrolled, kept while screens each mount their own shell. */
  let treeScroll = 0;

  const HIDDEN_KEY = "cadocs-sidebar-hidden";
  /** The sidebar of a wide window, hidden with its shortcut, stays so in this browser. */
  let sidebarHidden = $state(read());

  function read() {
    try {
      return localStorage.getItem(HIDDEN_KEY) === "1";
    } catch {
      return false;
    }
  }
</script>

<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";

  import { api, type Workspace } from "../lib/api";
  import { t } from "../lib/i18n";
  import { describe, Form } from "../lib/form.svelte";
  import {
    declineInvitation,
    joinInvitation,
    loadInvitations,
    pending,
  } from "../lib/invitations.svelte";
  import { acquireNav, canEdit, lastWorkspace, type Nav, type PageRow } from "../lib/nav.svelte";
  import { notify } from "../lib/notice.svelte";
  import { navigate, route } from "../lib/router.svelte";
  import { app, signOut } from "../lib/session.svelte";
  import { inText, isMac, keyNames, matches, shortcuts, type Action } from "../lib/shortcuts";
  import { nextTheme, theme } from "../lib/theme.svelte";
  import type { IconName } from "./icons";
  import IconButton from "./IconButton.svelte";
  import Notifications from "./Notifications.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";
  import NewWorkspace from "./NewWorkspace.svelte";
  import Source from "./Source.svelte";
  import Tree from "./Tree.svelte";
  import WhatsNew from "./WhatsNew.svelte";

  let {
    title,
    workspace = null,
    crumbs = [],
    crumbWorkspace = true,
    end,
    bare = false,
    guess = true,
    here = null,
    children,
  }: {
    title: string;
    workspace?: Workspace | null;
    /** Breadcrumb segments between the workspace and the title. */
    crumbs?: Crumb[];
    /** The breadcrumb starts with the workspace: not on its home, nor outside it. */
    crumbWorkspace?: boolean;
    /** What sits at the right of the top bar. */
    end?: Snippet;
    /** The content brings its own layout, as the page view does. */
    bare?: boolean;
    /** Without a `workspace`, show the one whose tree showed last, else the first one. A page
     * whose workspace is unknown shows none. */
    guess?: boolean;
    /** The page open, beside which the new page shortcut puts one. */
    here?: PageRow | null;
    children: Snippet;
  } = $props();

  const session = $derived(app.session!);
  const guessed = $derived.by(() => {
    const last = lastWorkspace(session.user.id)?.id;
    return session.workspaces.find((item) => item.id === last) ?? session.workspaces[0] ?? null;
  });
  const current = $derived(workspace ?? (guess ? guessed : null));

  let nav = $state<Nav | null>(null);
  /** The new workspace form is open in the selector. */
  let addingWorkspace = $state(false);

  async function closeAddingWorkspace() {
    addingWorkspace = false;
    await tick();
    sidebar?.querySelector<HTMLElement>(".new-workspace-row")?.focus();
  }

  $effect(() => {
    if (!current) {
      nav = null;
      return;
    }
    const held = acquireNav(session.user.id, current);
    nav = held.nav;
    return () => held.release();
  });

  $effect(() => {
    void session;
    untrack(() => void loadInvitations());
  });

  const answering = new Form();

  const leaving = new Form();

  async function logOut() {
    if (await leaving.run(() => api("POST", "/auth/logout"))) signOut();
  }

  const themeIcon: Record<string, IconName> = { light: "sun", dark: "moon", auto: "sun-moon" };

  const userItems = $derived<MenuItem[]>([
    { icon: "user", label: t("shell.account"), href: "/account" },
    { icon: "keyboard", label: t("shortcuts.title"), select: () => (showShortcuts = true) },
    {
      icon: themeIcon[theme.current]!,
      label: t("theme.button", { theme: t(`theme.${theme.current}`) }),
      select: nextTheme,
    },
    { icon: "log-out", label: t("shell.logOut"), select: () => void logOut() },
  ]);

  // The drawer of a narrow window: closed by default, and after every move to another address.
  const drawerId = $props.id();
  let drawer = $state(false);
  let sidebar = $state<HTMLElement>();
  let opener = $state<HTMLButtonElement>();

  $effect(() => {
    void route.path;
    void route.search;
    drawer = false;
  });

  async function openDrawer() {
    drawer = true;
    await tick();
    sidebar?.querySelector(".tree-row.selected")?.scrollIntoView({ block: "nearest" });
    sidebar?.querySelector<HTMLElement>("summary, a, button")?.focus();
  }

  function closeDrawer(refocus: boolean) {
    drawer = false;
    if (refocus) opener?.focus();
  }

  $effect(() => {
    if (!drawer) return;
    const key = (event: KeyboardEvent) => {
      // An open menu takes Escape for itself.
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (document.querySelector('.menu[role="menu"]')) return;
      closeDrawer(true);
    };
    const press = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target || sidebar?.contains(target) || opener?.contains(target)) return;
      // A menu of the sidebar sits in the top layer, outside it.
      if (target instanceof Element && target.closest(".menu")) return;
      closeDrawer(false);
    };
    window.addEventListener("keydown", key);
    window.addEventListener("pointerdown", press, true);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("pointerdown", press, true);
    };
  });

  const mac = isMac(navigator.platform);
  const searchKeys = keyNames("Mod-k", mac).join(" ");
  let showShortcuts = $state(false);

  function toggleSidebar() {
    if (matchMedia("(max-width: 840px)").matches) { // i18n-ignore
      if (drawer) closeDrawer(true);
      else void openDrawer();
      return;
    }
    const inside = sidebar?.contains(document.activeElement);
    sidebarHidden = !sidebarHidden;
    // The menu button that brings it back keeps the keyboard's place.
    if (sidebarHidden && inside) void tick().then(() => opener?.focus());
    try {
      localStorage.setItem(HIDDEN_KEY, sidebarHidden ? "1" : "0");
    } catch {
      // Storage can be blocked: the sidebar then shows again at the next load.
    }
  }

  async function newPage() {
    if (!nav) return;
    const beside = here && here.workspace_id === nav.workspace.id && canEdit(here.role) ? here : null;
    const space = beside?.space_id ?? nav.spaces.find((item) => canEdit(item.role))?.id;
    if (!space) return;
    try {
      const page = await nav.create(space, beside?.parent_id ?? null);
      navigate(`/?page=${page.id}`);
    } catch (error) {
      notify(describe(error));
    }
  }

  /** False leaves the key to the browser. */
  const actions: Record<Action, () => boolean | void> = {
    // From any screen of a workspace, or back to the field of the search screen.
    search: () => {
      const field = document.querySelector<HTMLInputElement>(".search-query input");
      if (field) {
        field.focus();
        field.select();
      } else if (current) {
        navigate(`/w/${current.slug}/search`);
      } else {
        return false;
      }
    },
    newPage: () => void newPage(),
    sidebar: toggleSidebar,
    editor: () => document.querySelector<HTMLElement>("main.page .ProseMirror")?.focus(),
    settings: () => navigate("/account"),
    help: () => (showShortcuts = true),
  };

  $effect(() => {
    const key = (event: KeyboardEvent) => {
      // A key held down repeats: one press, one action.
      if (event.defaultPrevented || event.isComposing || event.repeat || showShortcuts) return;
      for (const item of shortcuts.flatMap((group) => group.items)) {
        if (!item.action || !item.keys.some((keys) => matches(event, keys, mac))) continue;
        // A key without Ctrl or ⌘ types itself in a field or the editor.
        if (!item.keys[0]!.startsWith("Mod-") && inText(event.target)) return;
        if (actions[item.action]() !== false) event.preventDefault();
        return;
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  /** The tree keeps its scroll from one screen to the next. */
  function keepScroll(element: HTMLElement) {
    element.scrollTop = treeScroll;
    const save = () => (treeScroll = element.scrollTop);
    element.addEventListener("scroll", save, { passive: true });
    return () => element.removeEventListener("scroll", save);
  }
</script>

<svelte:head><title>{t("document.title", { title })}</title></svelte:head>

<div class="shell" class:drawer-open={drawer} class:sidebar-hidden={sidebarHidden}>
  <aside bind:this={sidebar} id={drawerId} class="sidebar">
    <!-- The drawer covers the menu button of the top bar, so it closes from here. -->
    <IconButton class="drawer-close" icon="x" verb={t("shell.closeSidebar")} onclick={() => closeDrawer(true)} />
    <details class="selector">
      <summary>
        <span class="selector-name">cadocs<span class="logo" aria-hidden="true"></span></span>
        <span class="selector-current">
          {current?.name ?? (guess ? t("workspace.none") : "…")} ▾
        </span>
        {#if pending.items.length > 0}
          <span class="badge">{t("workspace.pending", { count: pending.items.length })}</span>
        {/if}
      </summary>
      <ul class="rows">
        {#each session.workspaces as item (item.id)}
          <li>
            <a
              class="row"
              href="/w/{item.slug}"
              aria-current={route.path === `/w/${item.slug}` ? "page" : undefined}
            >
              {item.name}
            </a>
          </li>
        {/each}
        {#each pending.items as invitation (invitation.id)}
          <li class="invitation-row">
            <button
              class="row"
              type="button"
              disabled={answering.busy}
              onclick={() => void answering.run(() => joinInvitation(invitation))}
            >
              {t("invite.join", { workspace: invitation.workspace_name })}
            </button>
            <IconButton
              icon="x"
              verb={t("workspace.decline")}
              label={t("workspace.declineOf", { workspace: invitation.workspace_name })}
              disabled={answering.busy}
              onclick={() => void answering.run(() => declineInvitation(invitation))}
            />
          </li>
        {/each}
        {#if session.can_create_workspace && !addingWorkspace}
          <li>
            <button class="row new-workspace-row" type="button" onclick={() => (addingWorkspace = true)}>
              {t("workspace.new")}
            </button>
          </li>
        {/if}
      </ul>
      {#if answering.problem}<p class="problem" role="alert">{answering.problem}</p>{/if}
      {#if session.can_create_workspace && addingWorkspace}
        <NewWorkspace onclose={closeAddingWorkspace} />
      {/if}
    </details>

    {#if current}
      <a
        class="search-field"
        href="/w/{current.slug}/search"
        aria-label={t("search.title")}
        aria-keyshortcuts={mac ? "Meta+K" : "Control+K"}
      >
        <span>{t("search.field")}</span><kbd>{searchKeys}</kbd>
      </a>
      <ul class="rows">
        <li>
          <a
            class="row"
            href="/w/{current.slug}"
            aria-current={route.path === `/w/${current.slug}` ? "page" : undefined}
          >
            {t("shell.home")}
          </a>
        </li>
      </ul>
    {/if}

    <div class="sidebar-scroll" {@attach keepScroll}>
      {#if nav}<Tree {nav} />{/if}
    </div>

    {#if nav}<Notifications {nav} />{/if}

    {#if current || session.user.is_instance_admin}
      <nav class="sidebar-group" aria-label={t("shell.settings")}>
        <div class="label">{t("shell.settings")}</div>
        <ul class="rows">
          {#if current}
            <li>
              <a
                class="row"
                href="/w/{current.slug}/settings"
                aria-current={route.path === `/w/${current.slug}/settings` ? "page" : undefined}
              >
                {t("shell.workspace")}
              </a>
            </li>
          {/if}
          {#if session.user.is_instance_admin}<li>
            <a
              class="row"
              href="/admin"
              aria-current={route.path === "/admin" ? "page" : undefined}
            >
              {t("shell.admin")}
            </a>
          </li>{/if}
        </ul>
      </nav>
    {/if}

    <div class="sidebar-end">
      {#if leaving.problem}<p class="problem" role="alert">{leaving.problem}</p>{/if}
      <Menu label={t("shell.userMenu")} text={session.user.name} items={userItems} class="row user-button" />
      <Source withTheme={false} />
    </div>
  </aside>

  <div class="column">
    <header class="topbar">
      <IconButton
        bind:element={opener}
        class="drawer-button"
        icon="menu"
        verb={t("shell.openSidebar")}
        aria-expanded={drawer}
        aria-controls={drawerId}
        onclick={() => (sidebarHidden ? toggleSidebar() : drawer ? closeDrawer(false) : void openDrawer())}
      />
      <nav class="breadcrumb" aria-label={t("shell.location")}>
        {#if current && crumbWorkspace}
          <a href="/w/{current.slug}">{current.name}</a><span class="sep">/</span>
        {/if}
        {#each crumbs as crumb, index (index)}
          {#if crumb.href}<a href={crumb.href}>{crumb.label}</a>{:else}<span>{crumb.label}</span>{/if}
          <span class="sep">/</span>
        {/each}
        <span class="current" aria-current="page">{title}</span>
      </nav>
      {#if end}<div class="topbar-end">{@render end()}</div>{/if}
    </header>
    {#if bare}
      {@render children()}
    {:else}
      <main class="content">
        {@render children()}
      </main>
    {/if}
  </div>
</div>

<WhatsNew />
{#if showShortcuts}<Shortcuts onclose={() => (showShortcuts = false)} />{/if}
