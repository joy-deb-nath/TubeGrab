<script lang="ts">
  import { onMount } from "svelte";
  import { fade, scale, slide } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import { api, type Component, type SetupInfo } from "../api";
  import { settings, toast, checkTools, closeSetup } from "../state.svelte";
  import { updates, checkUpdates, runUpdates, busyReason } from "../updates.svelte";

  const ICONS: Record<string, string> = { ytdlp: "download", ffmpeg: "video", deno: "box" };
  const REQUIRED = new Set(["ytdlp", "ffmpeg"]);
  const BREW_INSTALL = '/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"';

  let info = $state<SetupInfo | null>(null);
  let logEl: HTMLPreElement | undefined = $state();

  let comps = $derived(updates.components);
  let missing = $derived(comps.filter((c) => c.source === "missing"));
  let installable = $derived(missing.filter((c) => c.action === "install"));
  let ready = $derived(comps.length > 0 && comps.every((c) => !REQUIRED.has(c.id) || c.source !== "missing"));
  let needsBrew = $derived(info?.os === "macos" && !info.installer);
  let firstRun = !settings.setupDone;

  async function recheck() {
    try {
      info = await api.setupInfo();
    } catch {}
    await Promise.all([checkTools(), checkUpdates(false)]);
  }

  onMount(recheck);

  $effect(() => {
    updates.log.length;
    if (logEl) logEl.scrollTop = logEl.scrollHeight;
  });

  function copy(text: string) {
    navigator.clipboard.writeText(text).then(
      () => toast("Copied", "success"),
      () => toast("Couldn't copy", "error"),
    );
  }

  function install(list: Component[]) {
    const reason = busyReason();
    if (reason) return toast(reason, "error");
    runUpdates(list);
  }
</script>

<div class="overlay" transition:fade={{ duration: 120 }}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="setup-title" transition:scale={{ duration: 160, start: 0.97 }}>
    <header>
      <h2 id="setup-title">{firstRun ? "Welcome to TubeGrab" : "Set up TubeGrab"}</h2>
      <p>
        TubeGrab uses three free, open-source tools to do the downloading. They're installed separately so you can keep them up to date.
        {#if ready}Everything required is in place.{:else}Install what's missing to get started.{/if}
      </p>
    </header>

    {#if needsBrew}
      <div class="brew">
        <div class="brew-head">
          <Icon name="alert" size={16} />
          <strong>Homebrew is needed to install these for you</strong>
        </div>
        <p>
          Homebrew is the standard package manager for macOS. Open <b>Terminal</b>, paste this command, and follow its prompts (it asks for your Mac password).
          Then come back and click <b>Re-check</b>.
        </p>
        <div class="cmd">
          <code>{BREW_INSTALL}</code>
          <button class="btn ghost sm" onclick={() => copy(BREW_INSTALL)}>Copy</button>
        </div>
        <p class="small">
          Prefer to do it yourself? Install yt-dlp, FFmpeg and Deno any way you like, then click Re-check.
          <button class="link" onclick={() => api.openUrl("https://brew.sh")}>About Homebrew</button>
        </p>
      </div>
    {:else if info && !info.installer}
      <div class="brew">
        <p>Install <b>yt-dlp</b>, <b>FFmpeg</b> and (recommended) <b>Deno</b> with your system's package manager, then click Re-check.</p>
      </div>
    {/if}

    <ul class="list">
      {#if !comps.length}
        {#each [0, 1, 2] as i (i)}
          <li><div class="tile skel"></div><div class="grow"><div class="skel line" style="width:35%"></div><div class="skel line sm" style="width:70%"></div></div></li>
        {/each}
      {/if}
      {#each comps as c (c.id)}
        {@const isMissing = c.source === "missing"}
        <li class:missing={isMissing}>
          <div class="tile"><Icon name={ICONS[c.id] ?? "box"} size={18} /></div>
          <div class="grow">
            <div class="title">
              <strong>{c.name}</strong>
              <span class="tag" class:req={REQUIRED.has(c.id)}>{REQUIRED.has(c.id) ? "Required" : "Recommended"}</span>
            </div>
            <div class="role">{c.role}</div>
            <!-- Without an installer the box above already says what to do. -->
            {#if isMissing && c.note && info?.installer}<p class="note">{c.note}</p>{/if}
          </div>
          <div class="side">
            {#if updates.running === c.id}
              <span class="pill"><span class="spinner sm"></span> Installing…</span>
            {:else if !isMissing}
              <span class="pill ok"><Icon name="check" size={12} stroke={2.6} /> {c.installed ? `v${c.installed}` : "Found"}</span>
            {:else if c.action === "install"}
              <button class="btn sm" disabled={!!updates.running} onclick={() => install([c])}>Install</button>
            {:else}
              <span class="pill bad">Not installed</span>
            {/if}
          </div>
        </li>
      {/each}
    </ul>

    {#if updates.log.length && updates.running}
      <pre bind:this={logEl} transition:slide={{ duration: 150 }}>{updates.log.join("\n")}</pre>
    {/if}

    <footer>
      <button class="btn ghost sm" disabled={updates.checking || !!updates.running} onclick={recheck}>
        {#if updates.checking}<span class="spinner sm"></span>{:else}<Icon name="refresh" size={14} />{/if} Re-check
      </button>
      <div class="grow"></div>
      {#if installable.length > 1}
        <button class="btn sm" disabled={!!updates.running} onclick={() => install(installable)}>
          <Icon name="download" size={14} /> Install all ({installable.length})
        </button>
      {/if}
      {#if ready}
        <button class="btn primary sm" disabled={!!updates.running} onclick={closeSetup}>Get started</button>
      {:else}
        <button class="btn ghost sm" disabled={!!updates.running} onclick={closeSetup}>Skip for now</button>
      {/if}
    </footer>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 38px 0 0 0;
    z-index: 80;
    display: grid;
    place-items: center;
    padding: 24px;
    background: color-mix(in srgb, var(--bg) 72%, transparent);
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
  }
  .dialog {
    width: min(600px, 100%);
    max-height: 100%;
    overflow-y: auto;
    padding: 24px 24px 18px;
    border-radius: 16px;
    background: var(--surface-elev);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
  }
  h2 {
    font-size: 19px;
    font-weight: 650;
  }
  header p {
    margin-top: 6px;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-2);
  }
  .brew {
    margin-top: 16px;
    padding: 12px 14px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--warning) 9%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 25%, transparent);
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--text-2);
  }
  .brew-head {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--warning);
    margin-bottom: 4px;
  }
  .brew-head strong {
    color: var(--text);
    font-size: 13px;
  }
  .brew .small {
    margin-top: 8px;
    font-size: 12px;
    color: var(--text-3);
  }
  .cmd {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
    padding: 6px 6px 6px 10px;
    border-radius: 8px;
    background: var(--bg-side);
    border: 1px solid var(--border);
  }
  .cmd code {
    flex: 1;
    min-width: 0;
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text);
    overflow-x: auto;
    white-space: nowrap;
    user-select: text;
  }
  .link {
    color: var(--accent);
    font-weight: 600;
  }
  .link:hover {
    text-decoration: underline;
  }
  .list {
    list-style: none;
    margin-top: 14px;
  }
  .list li {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 13px 0;
    border-top: 1px solid var(--border-soft);
  }
  .tile {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    flex: none;
    background: var(--surface-3);
    color: var(--text-2);
  }
  li.missing .tile {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title strong {
    font-size: 14px;
    font-weight: 600;
  }
  .tag {
    font-size: 10.5px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--surface-3);
    color: var(--text-2);
  }
  .tag.req {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .role {
    font-size: 12px;
    color: var(--text-3);
    margin-top: 2px;
  }
  .note {
    margin-top: 7px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .side {
    flex: none;
    padding-top: 4px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 99px;
    background: var(--surface-3);
    color: var(--text-2);
    white-space: nowrap;
  }
  .pill.ok {
    background: color-mix(in srgb, var(--success) 15%, transparent);
    color: var(--success);
  }
  .pill.bad {
    background: color-mix(in srgb, var(--danger) 15%, transparent);
    color: var(--danger);
  }
  .skel.line {
    height: 12px;
    border-radius: 5px;
    margin-top: 6px;
  }
  .skel.line.sm {
    height: 10px;
  }
  pre {
    max-height: 140px;
    overflow: auto;
    margin-top: 4px;
    padding: 10px 12px;
    border-radius: 9px;
    background: var(--bg-side);
    border: 1px solid var(--border);
    font-family: var(--mono);
    font-size: 11px;
    line-height: 1.6;
    color: var(--text-2);
    white-space: pre-wrap;
    word-break: break-word;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--border-soft);
  }
</style>
