<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import { isMac } from "../platform";

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    let un: (() => void) | undefined;
    const sync = async () => (maximized = await win.isMaximized());
    sync();
    win.onResized(sync).then((f) => (un = f));
    return () => un?.();
  });
</script>

<!-- On macOS the native traffic lights sit on the left (titleBarStyle "Overlay"), so the custom buttons are Windows/Linux only. -->
<header class="titlebar" class:mac={isMac} data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <svg width="18" height="18" viewBox="0 0 1024 1024" aria-hidden="true">
      <defs>
        <linearGradient id="tb-g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff5f6d" /><stop offset="1" stop-color="#e0245e" /></linearGradient>
      </defs>
      <rect x="64" y="64" width="896" height="896" rx="220" fill="url(#tb-g)" />
      <path d="M512 250v330M362 440l150 150 150-150M300 700h424" fill="none" stroke="#fff" stroke-width="96" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <span data-tauri-drag-region>TubeGrab</span>
  </div>
  {#if !isMac}
  <div class="controls">
    <button aria-label="Minimize" onclick={() => win.minimize()}><Icon name="min" size={16} stroke={1.5} /></button>
    <button aria-label={maximized ? "Restore" : "Maximize"} onclick={() => win.toggleMaximize()}>
      <Icon name={maximized ? "restore" : "max"} size={14} stroke={1.5} />
    </button>
    <button class="close" aria-label="Close" onclick={() => win.close()}><Icon name="x" size={16} stroke={1.5} /></button>
  </div>
  {/if}
</header>

<style>
  .titlebar {
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    user-select: none;
    flex: none;
    background: var(--bg-side);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding-left: 16px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
    height: 100%;
    flex: 1;
  }
  .titlebar.mac .brand {
    padding-left: 84px;
  }
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--text-2);
    border-radius: 0;
    transition: background 0.1s;
  }
  .controls button:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .controls .close:hover {
    background: #e81123;
    color: #fff;
  }
</style>
