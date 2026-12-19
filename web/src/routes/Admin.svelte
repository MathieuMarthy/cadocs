<script lang="ts">
  import { onMount, tick } from "svelte";

  import Field from "../components/Field.svelte";
  import IconButton from "../components/IconButton.svelte";
  import Menu, { type MenuItem } from "../components/Menu.svelte";
  import Shell from "../components/Shell.svelte";
  import { copy } from "../lib/actions";
  import { api, ApiError, installPlugin, type Page } from "../lib/api";
  import { describe, Form } from "../lib/form.svelte";
  import { app, refreshSession } from "../lib/session.svelte";
  import { type Key, t } from "../lib/i18n";
  import { en } from "../lib/i18n/en";
  import { type Installed, labelOf } from "../lib/plugins.svelte";

  interface AdminUser {
    id: string;
    email: string;
    name: string;
    is_instance_admin: boolean;
    disabled_at: number | string | null;
  }

  let users = $state<AdminUser[]>([]);
  let cursor = $state<string | null>(null);
  /** The one reset link on screen, which the server shows once. */
  let reset = $state<{ user: string; link: string } | null>(null);
  const list = new Form();
  const action = new Form();

  async function load(after: string | null) {
    await list.run(async () => {
      const query = after ? `?cursor=${encodeURIComponent(after)}` : "";
      const page = await api<Page<AdminUser>>("GET", `/admin/users${query}`);
      users = after ? [...users, ...page.items] : page.items;
      cursor = page.next_cursor;
    });
  }

  onMount(() => void load(null));

  interface AdminPlugin extends Installed {
    builtin: boolean;
    versions: { version: string; builtin: boolean }[];
  }

  let plugins = $state<AdminPlugin[] | null>(null);
  /** Whether the operator lets this screen install plugins (ADR 0036). */
  let upload = $state(false);
  // The guide's catalogue of official plugins (ADR 0036): the server fetches none itself.
  const CATALOGUE = "https://mathieumarthy.github.io/cadocs/configure/catalogue";
  const pluginList = new Form();
  const loadPlugins = () =>
    pluginList.run(async () => {
      ({ upload, plugins } = await api<{ upload: boolean; plugins: AdminPlugin[] }>("GET", "/admin/plugins"));
    });
  onMount(() => void loadPlugins());

  /** Whether the account has a password to prove it is there; one with none needs a fresh login. */
  let hasPassword = $state(true);
  onMount(() => {
    api<{ password: boolean }>("GET", "/me/identities").then(
      (read) => (hasPassword = read.password),
      () => {},
    );
  });

  /** What the password prompt confirms: a zip to install, or a version to remove. */
  let pending = $state<{ file: File } | { id: string; version: string } | null>(null);
  let pluginPassword = $state("");
  let dragging = $state(false);
  const pluginChange = new Form();
  /** The server's details of the rule a refused zip broke, such as the entry or the manifest rule. */
  let detail = $state("");

  function ask(next: NonNullable<typeof pending>) {
    pending = next;
    pluginPassword = "";
    pluginChange.problem = null;
    pluginChange.fields = {};
  }

  function drop(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    const file = event.dataTransfer?.files[0];
    // A prompt whose request runs stays until it ends.
    if (file && !pluginChange.busy) ask({ file });
  }

  /** A refused zip, in the catalogue's words for the rule it broke. */
  function refusal(code: string) {
    const key = `plugins.rule.${code}`;
    return key in en ? t(key as Key, { detail }) : pluginChange.field("file");
  }

  async function confirmPlugin(event: SubmitEvent) {
    event.preventDefault();
    const what = pending;
    if (!what) return;
    const password = hasPassword ? pluginPassword : null;
    const done = await pluginChange.run(async () => {
      try {
        if ("file" in what) return await installPlugin(what.file, password);
        const path = `/admin/plugins/${encodeURIComponent(what.id)}/${encodeURIComponent(what.version)}`;
        await api("DELETE", path, password === null ? {} : { current_password: password });
      } catch (error) {
        detail = error instanceof ApiError ? error.message : "";
        throw error;
      }
      // A zip over the body limit is a `413`, whose server message speaks of imports.
    }, (error) => (error instanceof ApiError && error.status === 413 ? t("plugins.zipTooLarge") : describe(error)));
    if (!done) return;
    if (pending === what) pending = null;
    await loadPlugins();
  }

  /** A change to one's own account can end the session or the right to be here. */
  async function afterChange(id: string) {
    if (id === app.session?.user.id) await refreshSession();
  }

  async function change(user: AdminUser, changes: object) {
    await action.run(async () => {
      const updated = await api<AdminUser>("PATCH", `/admin/users/${user.id}`, changes);
      users = users.map((item) => (item.id === updated.id ? updated : item));
      await afterChange(user.id);
    });
  }

  async function remove(user: AdminUser) {
    await action.run(async () => {
      await api("DELETE", `/admin/users/${user.id}`);
      users = users.filter((item) => item.id !== user.id);
      await afterChange(user.id);
    });
  }

  async function resetLink(user: AdminUser) {
    await action.run(async () => {
      const path = `/admin/users/${user.id}/password-reset`;
      const { link } = await api<{ link: string }>("POST", path);
      reset = { user: user.id, link };
    });
  }

  /** The user whose deletion waits for a second press. */
  let deleting = $state<string | null>(null);

  const isSelf = (user: AdminUser) => user.id === app.session?.user.id;

  /** No one demotes, disables or deletes themselves from here: another admin does. */
  function actions(user: AdminUser): MenuItem[] {
    const reset: MenuItem = {
      icon: "link",
      label: t("admin.resetLink"),
      select: () => void resetLink(user),
    };
    if (isSelf(user)) return [reset];
    return [
      {
        icon: "settings",
        label: t(user.is_instance_admin ? "admin.demote" : "admin.promote"),
        select: () => void change(user, { is_instance_admin: !user.is_instance_admin }),
      },
      {
        icon: user.disabled_at ? "rotate-ccw" : "log-out",
        label: t(user.disabled_at ? "admin.enable" : "admin.disable"),
        select: () => void change(user, { disabled: !user.disabled_at }),
      },
      reset,
      {
        icon: "trash-2",
        label: t("admin.delete"),
        destructive: true,
        danger: true,
        select: () => (deleting = user.id),
      },
    ];
  }

  const focus = (element: HTMLElement) => element.focus();

  /** Ends the deletion prompt, giving focus back to the user's menu button. */
  async function stopDeleting(user: AdminUser, refocus: boolean) {
    deleting = null;
    if (!refocus) return;
    await tick();
    document.querySelector<HTMLElement>(`[data-user="${user.id}"] .record-menu`)?.focus();
  }
</script>

<Shell title={t("shell.admin")} crumbWorkspace={false}>
  <h1>{t("shell.admin")}</h1>

  <h2>{t("admin.users")}</h2>
  {#if list.problem}<p class="problem" role="alert">{list.problem}</p>{/if}
  {#if action.problem}<p class="problem" role="alert">{action.problem}</p>{/if}
  <ul class="records">
    {#each users as user (user.id)}
      <li class="record" data-user={user.id}>
        <div class="record-who">
          {user.name}{#if isSelf(user)}&nbsp;<span class="you">{t("admin.you")}</span>{/if}
          <span>{user.email}</span>
        </div>
        <span class="badges">
          {#if user.is_instance_admin}<span class="badge">{t("admin.badge")}</span>{/if}
          {#if user.disabled_at}<span class="badge">{t("admin.disabled")}</span>{/if}
        </span>
        <Menu label={t("menu.moreFor", { name: user.name })} items={actions(user)} class="record-menu" />
        {#if deleting === user.id}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="record-link actions"
            onkeydown={(event) => {
              if (event.key !== "Escape") return;
              event.preventDefault();
              void stopDeleting(user, true);
            }}
          >
            <span class="meta">{t("admin.deleteConfirm", { name: user.name })}</span>
            <button
              class="button danger"
              type="button"
              disabled={action.busy}
              onclick={() => {
                void stopDeleting(user, false);
                void remove(user);
              }}
              {@attach focus}>{t("admin.delete")}</button
            >
            <button
              class="button secondary"
              type="button"
              onclick={() => void stopDeleting(user, true)}
            >
              {t("common.cancel")}
            </button>
          </div>
        {/if}
        {#if reset?.user === user.id}
          <div class="record-link reset-link">
            <Field label={t("admin.oneTimeLink")} value={reset.link} readonly />
            <IconButton
              icon="copy"
              verb={t("admin.copy")}
              label={t("admin.copyReset")}
              onclick={() => reset && void copy(reset.link)}
            />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if cursor}
    <button class="button" type="button" disabled={list.busy} onclick={() => load(cursor)}>
      {t("common.loadMore")}
    </button>
  {/if}

  <section aria-labelledby="plugins-heading">
    <h2 id="plugins-heading">{t("plugins.title")}</h2>
    {#if pluginList.problem}<p class="problem" role="alert">{pluginList.problem}</p>{/if}
    {#if upload}
      <!-- svelte-ignore a11y_no_static_element_interactions (the button inside picks the same file) -->
      <div
        class="drop"
        class:dragging
        ondragover={(event) => {
          event.preventDefault();
          dragging = true;
        }}
        ondragleave={() => (dragging = false)}
        ondrop={drop}
      >
        <span>{t("plugins.drop")}</span>
        <label class="button">
          {t("plugins.pick")}
          <input
            type="file"
            accept=".zip,application/zip"
            disabled={pluginChange.busy}
            onchange={(event) => {
              const file = event.currentTarget.files?.[0];
              // Picking the same file again still asks.
              event.currentTarget.value = "";
              if (file) ask({ file });
            }}
          />
        </label>
      </div>
    {:else if plugins}
      <p class="meta">{t("plugins.uploadOff")}</p>
    {/if}
    <p class="meta"><a href={CATALOGUE} target="_blank" rel="noreferrer">{t("plugins.catalogue")}</a></p>
    {#if pending}
      <form class="plugin-prompt" onsubmit={confirmPlugin}>
        <p class="meta">
          {"file" in pending
            ? t("plugins.installOf", { file: pending.file.name })
            : t("plugins.removeAsk", { name: `${pending.id} ${pending.version}` })}
        </p>
        {#if hasPassword}
          <Field
            label={t("form.currentPassword")}
            type="password"
            bind:value={pluginPassword}
            autocomplete="current-password"
            problem={pluginChange.field("current_password")}
            {@attach focus}
          />
        {/if}
        {#if pluginChange.fields.file}
          <p class="problem" role="alert">{refusal(pluginChange.fields.file)}</p>
        {/if}
        {#if pluginChange.fields.session}<p class="problem" role="alert">{t("account.stale")}</p>{/if}
        {#if pluginChange.problem}<p class="problem" role="alert">{pluginChange.problem}</p>{/if}
        <div class="actions">
          <button class="button" class:danger={!("file" in pending)} type="submit" disabled={pluginChange.busy}>
            {t("file" in pending ? "plugins.install" : "plugins.remove")}
          </button>
          <button class="button secondary" type="button" disabled={pluginChange.busy} onclick={() => (pending = null)}>
            {t("common.cancel")}
          </button>
        </div>
      </form>
    {/if}
    {#if plugins?.length === 0}<p class="meta">{t("plugins.none")}</p>{/if}
    <ul class="records">
      {#each plugins ?? [] as plugin (plugin.id)}
        <li class="record">
          <div class="record-who">{labelOf(plugin.name)} <span>{plugin.id} {plugin.version}</span>
            {#if plugin.description}<p class="record-note">{labelOf(plugin.description)}</p>{/if}
          </div>
          <span class="badges">
            <span class="badge">{t(plugin.family === "user" ? "plugins.user" : "plugins.content")}</span>
            {#if plugin.builtin}<span class="badge">{t("plugins.builtin")}</span>{/if}
          </span>
          <ul class="versions record-link" aria-label={t("plugins.versionsOf", { name: labelOf(plugin.name) })}>
            {#each plugin.versions as one (one.version)}
              <li>
                {one.version}
                {#if one.builtin}
                  <span class="badge">{t("plugins.builtin")}</span>
                {:else if upload}
                  <IconButton
                    icon="trash-2"
                    verb={t("plugins.remove")}
                    label={t("plugins.removeOf", { name: `${plugin.id} ${one.version}` })}
                    disabled={pluginChange.busy}
                    onclick={() => ask({ id: plugin.id, version: one.version })}
                  />
                {/if}
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ul>
  </section>
</Shell>

<style>
  /* The zone a zip is dropped on, its button picking one instead. */
  .drop {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-4);
    padding: var(--space-4);
    border: 1px dashed var(--line);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 13px;
  }

  .drop.dragging {
    border-color: var(--ink);
  }

  /* The input is the label's: hidden, it still takes focus and gets its name from the label. */
  .drop input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }

  .drop label {
    position: relative;
  }

  .drop label:has(input:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .plugin-prompt {
    margin-bottom: var(--space-4);
  }

  .versions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    margin: 0;
    padding: 0;
    color: var(--muted);
    font-size: 12px;
    list-style: none;
  }

  .versions li {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
</style>
