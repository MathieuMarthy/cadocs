<script lang="ts" module>
  import { releaseNotes } from "../lib/i18n";

  const KEY = "cadocs-version";
  const NONE: ReturnType<typeof releaseNotes> = [];

  /** Read once per page load: a screen drawn again, as a change of language does, keeps it until closed. */
  let unseen: ReturnType<typeof releaseNotes> | null = null;

  function read() {
    try {
      const seen = localStorage.getItem(KEY);
      localStorage.setItem(KEY, __VERSION__);
      return releaseNotes(seen, __VERSION__);
    } catch {
      return NONE; // Storage can be blocked: no release to compare with.
    }
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../lib/i18n";
  import IconButton from "./IconButton.svelte";

  /** What changed since the release this browser last ran (step 81), shown once after an upgrade. */
  unseen ??= read();
  const releases = unseen.map((release) => ({
    version: release.version,
    kinds: [
      { heading: t("news.features"), keys: release.features },
      { heading: t("news.fixes"), keys: release.fixes },
    ].filter((kind) => kind.keys.length > 0),
  }));
  // Several releases missed: each gets its version as a heading, and its kinds one level below.
  const several = releases.length > 1;
  const headingId = $props.id();
  let dialog = $state<HTMLDialogElement>();

  onMount(() => dialog?.showModal());
</script>

{#if releases.length}
  <dialog
    bind:this={dialog}
    class="dialog news-dialog"
    aria-labelledby={headingId}
    onclose={() => (unseen = NONE)}
  >
    <div class="dialog-head">
      <h2 id={headingId}>{t("news.title", { version: __VERSION__ })}</h2>
      <IconButton icon="x" verb={t("news.close")} onclick={() => dialog?.close()} />
    </div>
    {#each releases as release (release.version)}
      {#if several}<h3>{release.version}</h3>{/if}
      {#each release.kinds as kind (kind.heading)}
        <svelte:element this={several ? "h4" : "h3"} class="label">{kind.heading}</svelte:element>
        <ul>
          {#each kind.keys as key (key)}<li>{t(key)}</li>{/each}
        </ul>
      {/each}
    {/each}
  </dialog>
{/if}
