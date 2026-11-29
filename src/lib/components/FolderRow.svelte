<script lang="ts">
  import Icon from "../Icon.svelte";
  import { api } from "../api";
  import { settings } from "../state.svelte";

  async function change() {
    const p = await api.pickFolder(settings.outputDir);
    if (p) settings.outputDir = p;
  }
</script>

<div class="folder">
  <button class="path" title="Open folder" onclick={() => settings.outputDir && api.revealPath(settings.outputDir)}>
    <Icon name="folder" size={16} />
    <span>{settings.outputDir || "Downloads"}</span>
  </button>
  <button class="btn ghost sm" onclick={change}>Change</button>
</div>

<style>
  .folder {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .path {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 6px 8px;
    border-radius: 8px;
    color: var(--text-2);
    font-size: 12.5px;
  }
  .path:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .path span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
