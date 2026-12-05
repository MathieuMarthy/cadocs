<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../lib/i18n";
  import { labelOf, registered } from "../lib/plugins.svelte";
  import { isMac, keyNames, shortcuts } from "../lib/shortcuts";
  import IconButton from "./IconButton.svelte";

  /** The keyboard shortcuts (step 80), opened with `?` or from the user menu. */
  let { onclose }: { onclose: () => void } = $props();

  const mac = isMac(navigator.platform);
  const headingId = $props.id();
  let dialog = $state<HTMLDialogElement>();

  onMount(() => dialog?.showModal());
</script>

<dialog bind:this={dialog} class="dialog shortcuts-dialog" aria-labelledby={headingId} {onclose}>
  <div class="dialog-head">
    <h2 id={headingId}>{t("shortcuts.title")}</h2>
    <IconButton icon="x" verb={t("shortcuts.close")} onclick={() => dialog?.close()} />
  </div>
  {#each shortcuts as group (group.name)}
    <h3 class="label">{t(group.name)}</h3>
    <table>
      <tbody>
        {#each group.items as item (item.does)}
          <tr>
            <th>{t(item.does)}</th>
            <td>
              {#each item.keys as keys, index (keys)}
                {#if index > 0}<span> {t("shortcuts.or")} </span>{/if}
                {#each keyNames(keys, mac) as name, at (at)}<kbd>{name}</kbd>{/each}
              {/each}
            </td>
          </tr>
        {/each}
        <!-- Plugin shortcuts hold while a page is open, so they go with the editor's. -->
        {#if group.name === "shortcuts.inEditor"}
          {#each registered.shortcuts as item (item.keys)}
            <tr>
              <th>{labelOf(item.label)}</th>
              <td>{#each keyNames(item.keys, mac) as name, at (at)}<kbd>{name}</kbd>{/each}</td>
            </tr>
          {/each}
        {/if}
      </tbody>
    </table>
  {/each}
</dialog>
