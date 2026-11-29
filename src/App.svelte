<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { fade } from "svelte/transition";
  import Icon from "./lib/Icon.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import Toasts from "./lib/components/Toasts.svelte";
  import Setup from "./lib/components/Setup.svelte";
  import Home from "./lib/views/Home.svelte";
  import Browse from "./lib/views/Browse.svelte";
  import Queue from "./lib/views/Queue.svelte";
  import Settings from "./lib/views/Settings.svelte";
  import { api } from "./lib/api";
  import { nav, go, settings, tools, checkTools, initSettings, openInBrowse, openInHome, setup, openSetup, type View } from "./lib/state.svelte";
  import { queue, enqueueWithToast, currentFormat } from "./lib/queue.svelte";
  import { classifyUrl, extractUrls, isUrl } from "./lib/util";
  import { pending, scheduleAutoCheck } from "./lib/updates.svelte";
  import { isMod, shortcut } from "./lib/platform";

  const NAV: { id: View; label: string; icon: string; key: string }[] = [
    { id: "home", label: "Download", icon: "download", key: "1" },
    { id: "browse", label: "Channels", icon: "library", key: "2" },
    { id: "queue", label: "Queue", icon: "queue", key: "3" },
  ];

  let activeJobs = $derived(queue.jobs.filter((j) => j.status === "running" || j.status === "queued"));
  let active = $derived(activeJobs.length);
  let overall = $derived(active ? activeJobs.reduce((a, j) => a + (j.progress ?? 0), 0) / active : 0);
  let dragging = $state(false);
  let dragDepth = 0;

  const isList = (u: string) => ["channel", "playlist"].includes(classifyUrl(u));

  function route(urls: string[], autoStart = false, mode?: "video" | "audio") {
    if (!urls.length) return;
    if (urls.length > 1) {
      nav.batchText = urls.join("\n");
      go("home");
      return;
    }
    const u = urls[0];
    if (isList(u)) return openInBrowse(u);
    if (autoStart) {
      enqueueWithToast([{ url: u, opts: { ...currentFormat(), ...(mode ? { mode } : {}) } }]);
      return;
    }
    if (mode) settings.mode = mode;
    openInHome(u);
  }

  function handleDeepLink(raw: string) {
    let u: URL;
    try {
      u = new URL(raw);
    } catch {
      return;
    }
    if (u.protocol !== "tubegrab:") return;
    const action = (u.hostname || u.pathname.replace(/^\/+/, "").split(/[/?]/)[0] || "open").toLowerCase();
    const urls = [...u.searchParams.getAll("url"), ...(u.searchParams.get("urls")?.split(",") ?? [])]
      .map((s) => s.trim())
      .filter(isUrl);
    const m = u.searchParams.get("mode");
    const mode = m === "audio" || m === "video" ? m : undefined;
    if (action === "batch") {
      if (urls.length) {
        nav.batchText = urls.join("\n");
        go("home");
      }
      return;
    }
    route(urls, action === "download" || settings.extAutoStart, mode);
  }

  function onDragEnter(e: DragEvent) {
    if (!e.dataTransfer?.types.some((t) => t === "text/uri-list" || t === "text/plain")) return;
    e.preventDefault();
    dragDepth++;
    dragging = true;
  }
  function onDragLeave() {
    dragDepth = Math.max(0, dragDepth - 1);
    if (!dragDepth) dragging = false;
  }
  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragDepth = 0;
    dragging = false;
    const text = e.dataTransfer?.getData("text/uri-list") || e.dataTransfer?.getData("text/plain") || "";
    route(extractUrls(text));
  }

  function onKey(e: KeyboardEvent) {
    if (!isMod(e) || e.altKey) return;
    const item = NAV.find((n) => n.key === e.key);
    if (item) {
      e.preventDefault();
      go(item.id);
    } else if (e.key === ",") {
      e.preventDefault();
      go("settings");
    }
  }

  onMount(() => {
    initSettings();
    // First launch, or yt-dlp missing: show what's needed and offer to install it.
    checkTools().then(() => {
      if (!settings.setupDone || !tools.status?.ytdlp) openSetup();
    });
    scheduleAutoCheck();
    api
      .startupLinks()
      .then((links) => links.forEach(handleDeepLink))
      .catch(() => {});
    const un = listen<string[]>("deep-link", (e) => e.payload.forEach(handleDeepLink));
    // Hide the browser's default context menu outside text fields for a native feel.
    const ctx = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest("input, textarea")) e.preventDefault();
    };
    if (!import.meta.env.DEV) window.addEventListener("contextmenu", ctx);
    return () => {
      un.then((f) => f());
      window.removeEventListener("contextmenu", ctx);
    };
  });
</script>

<svelte:window
  onkeydown={onKey}
  ondragenter={onDragEnter}
  ondragleave={onDragLeave}
  ondragover={(e) => e.preventDefault()}
  ondrop={onDrop} />

<div class="shell">
  <TitleBar />
  <div class="frame">
    <nav class="side">
      {#each NAV as n (n.id)}
        <button class="nav" class:on={nav.view === n.id} onclick={() => go(n.id)} title="{n.label} ({shortcut(n.key)})">
          <span class="nav-ico"><Icon name={n.icon} size={19} /></span>
          <span class="nav-label">{n.label}</span>
          {#if n.id === "queue" && active}
            <span class="badge-count">{active}</span>
          {/if}
        </button>
      {/each}

      {#if active}
        <button class="mini-progress" onclick={() => go("queue")} transition:fade={{ duration: 150 }}>
          <span class="mini-top"><span class="spinner sm"></span> {active} active</span>
          <span class="mini-bar"><span style="width:{overall * 100}%"></span></span>
        </button>
      {/if}

      <div class="side-bottom">
        <button class="nav" class:on={nav.view === "settings"} onclick={() => go("settings")} title="Settings ({shortcut(",")})">
          <span class="nav-ico"><Icon name="settings" size={19} /></span>
          <span class="nav-label">Settings</span>
          {#if !tools.checking && !tools.status?.ytdlp}<span class="dot-warn"></span>
          {:else if pending().length}<span class="dot-upd" title="Updates available"></span>{/if}
        </button>
      </div>
    </nav>

    <main>
      {#if !tools.checking && !tools.status?.ytdlp}
        <div class="banner">
          <Icon name="alert" size={16} />
          <span><strong>yt-dlp wasn't found.</strong> {tools.status?.error ?? ""}</span>
          <button class="btn ghost sm" onclick={openSetup}>Set up</button>
          <button class="btn ghost sm" onclick={checkTools}>Re-check</button>
        </div>
      {/if}
      <div class="view" class:hidden={nav.view !== "home"}><Home /></div>
      <div class="view fill" class:hidden={nav.view !== "browse"}><Browse /></div>
      <div class="view" class:hidden={nav.view !== "queue"}><Queue /></div>
      <div class="view" class:hidden={nav.view !== "settings"}><Settings /></div>
    </main>
  </div>

  {#if dragging}
    <div class="drop" transition:fade={{ duration: 100 }}>
      <div class="drop-card">
        <Icon name="download" size={30} />
        <strong>Drop to grab</strong>
        <span>Videos open for download · channels & playlists open in the browser</span>
      </div>
    </div>
  {/if}

  {#if setup.open}<Setup />{/if}

  <Toasts />
</div>

<style>
  .shell {
    height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .frame {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .side {
    width: 196px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px 12px;
    background: var(--bg-side);
  }
  .nav {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    height: 40px;
    padding: 0 10px;
    border-radius: 10px;
    color: var(--text-2);
    font-size: 13.5px;
    font-weight: 500;
    transition:
      background 0.12s,
      color 0.12s;
  }
  .nav:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .nav.on {
    background: var(--surface-elev);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }
  .nav.on::before {
    content: "";
    position: absolute;
    left: -10px;
    top: 11px;
    bottom: 11px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--accent);
  }
  .nav-ico {
    display: grid;
    place-items: center;
  }
  .nav.on .nav-ico {
    color: var(--accent);
  }
  .badge-count {
    margin-left: auto;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 99px;
    display: grid;
    place-items: center;
    font-size: 11px;
    font-weight: 700;
    background: var(--accent);
    color: #fff;
  }
  .dot-warn {
    margin-left: auto;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warning);
  }
  .dot-upd {
    margin-left: auto;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  .mini-progress {
    margin-top: 10px;
    padding: 10px;
    border-radius: 10px;
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 8px;
    text-align: left;
  }
  .mini-top {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--text-2);
  }
  .mini-bar {
    height: 4px;
    border-radius: 99px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .mini-bar span {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    transition: width 0.3s;
  }
  .side-bottom {
    margin-top: auto;
  }
  main {
    flex: 1;
    min-width: 0;
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border-top-left-radius: 14px;
    border-top: 1px solid var(--border-soft);
    border-left: 1px solid var(--border-soft);
    overflow: hidden;
  }
  .view {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .view.fill {
    overflow: hidden;
  }
  .view.hidden {
    display: none;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    font-size: 12.5px;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    border-bottom: 1px solid color-mix(in srgb, var(--warning) 25%, transparent);
  }
  .banner span {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .drop {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--bg) 70%, transparent);
    backdrop-filter: blur(6px);
  }
  .drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 36px 48px;
    border-radius: 20px;
    border: 2px dashed var(--accent);
    background: var(--surface-elev);
    color: var(--accent);
    box-shadow: var(--shadow-lg);
    pointer-events: none;
  }
  .drop-card strong {
    color: var(--text);
    font-size: 17px;
  }
  .drop-card span {
    color: var(--text-3);
    font-size: 12.5px;
  }
</style>
