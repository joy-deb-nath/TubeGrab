<script lang="ts">
  import { untrack } from "svelte";
  import { slide } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import { api, type Component } from "../api";
  import { settings, nav } from "../state.svelte";
  import { updates, pending, checkUpdates, runUpdates, busyReason } from "../updates.svelte";

  const ICONS: Record<string, string> = { ytdlp: "download", ffmpeg: "video", deno: "box" };
  const SOURCE: Record<string, string> = {
    pip: "pip",
    winget: "winget",
    scoop: "scoop",
    brew: "Homebrew",
    standalone: "self-updating",
    manual: "manual install",
    missing: "not installed",
  };

  let expanded = $state<Record<string, boolean>>({});
  let logEl: HTMLPreElement | undefined = $state();
  let now = $state(Date.now());

  let todo = $derived(pending());
  let busy = $derived(busyReason());
  let checkedLabel = $derived.by(() => {
    if (!updates.checkedAt) return "Not checked yet";
    const m = Math.floor((now - updates.checkedAt) / 60000);
    if (m < 1) return "Checked just now";
    if (m < 60) return `Checked ${m} min ago`;
    const h = Math.floor(m / 60);
    return h < 24 ? `Checked ${h} h ago` : `Checked ${Math.floor(h / 24)} d ago`;
  });

  // Fast local scan the first time Settings opens (no network).
  $effect(() => {
    if (nav.view === "settings" && !updates.components.length) untrack(() => checkUpdates(false));
  });
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(t);
  });
  $effect(() => {
    updates.log.length;
    if (logEl) logEl.scrollTop = logEl.scrollHeight;
  });

  function status(c: Component): { text: string; kind: "ok" | "warn" | "bad" | "muted" } | null {
    if (c.source === "missing") return { text: "Not installed", kind: "bad" };
    if (c.updateAvailable && !c.action) return { text: "Update available", kind: "warn" };
    if (c.updateAvailable) return null;
    if (updates.online) return { text: "Up to date", kind: "ok" };
    return { text: "Not checked", kind: "muted" };
  }

  function ytdlpSelfUpdate(c: Component) {
    return c.packages.some((p) => p.name.toLowerCase() === "yt-dlp");
  }
</script>

<section class="card upd">
  <div class="head">
    <div>
      <h3>Components & updates</h3>
      <span class="when">
        {#if updates.checking}<span class="spinner sm"></span> Checking…{:else}{checkedLabel}{/if}
      </span>
    </div>
    <div class="head-btns">
      <button class="btn ghost sm" disabled={updates.checking || !!updates.running} onclick={() => checkUpdates(true)}>
        <Icon name="refresh" size={14} /> Check for updates
      </button>
      {#if todo.length}
        <button class="btn primary sm" disabled={!!updates.running || !!busy} onclick={() => runUpdates(todo)}>
          <Icon name="download" size={14} /> Update all ({todo.length})
        </button>
      {/if}
    </div>
  </div>

  {#if busy && todo.length}
    <p class="busy"><Icon name="alert" size={14} /> {busy}</p>
  {/if}
  {#if updates.error}<p class="err">{updates.error}</p>{/if}

  {#if !updates.components.length && updates.checking}
    {#each [0, 1, 2] as i (i)}
      <div class="comp"><div class="tile skel"></div><div class="grow"><div class="skel line" style="width:40%"></div><div class="skel line sm" style="width:65%"></div></div></div>
    {/each}
  {/if}

  {#each updates.components as c (c.id)}
    {@const st = status(c)}
    <div class="comp" class:attn={c.updateAvailable || c.source === "missing"}>
      <div class="tile"><Icon name={ICONS[c.id] ?? "box"} size={18} /></div>
      <div class="grow">
        <div class="title">
          <strong>{c.name}</strong>
          <span class="src">{SOURCE[c.source] ?? c.source}</span>
        </div>
        <div class="role">{c.role}</div>
        {#if c.installed}
          <div class="ver">
            <span class="mono">v{c.installed}</span>
            {#if c.latest && c.latest !== c.installed && c.updateAvailable}
              <Icon name="back" size={12} class="arrow" />
              <span class="mono new">v{c.latest}</span>
            {/if}
            {#if c.path}
              <button class="path" title={c.path} onclick={() => c.path && api.revealPath(c.path)}>{c.path}</button>
            {/if}
          </div>
        {/if}
        {#if c.note}<p class="note">{c.note}</p>{/if}
        {#if c.error}<p class="note bad">Couldn't check online: {c.error}</p>{/if}
        {#if c.packages.length}
          <button class="pk-toggle" onclick={() => (expanded[c.id] = !expanded[c.id])}>
            {ytdlpSelfUpdate(c) ? `${c.packages.length} package${c.packages.length > 1 ? "s" : ""}` : `${c.packages.length} supporting package${c.packages.length > 1 ? "s" : ""}`} to update
            <Icon name="chevron" size={13} class={expanded[c.id] ? "flip" : ""} />
          </button>
          {#if expanded[c.id]}
            <ul class="pkgs" transition:slide={{ duration: 150 }}>
              {#each c.packages as p (p.name)}
                <li><span>{p.name}</span><span class="mono">{p.from ?? "new"} → <b>{p.to}</b></span></li>
              {/each}
            </ul>
          {/if}
        {/if}
      </div>
      <div class="side">
        {#if updates.running === c.id}
          <span class="pill"><span class="spinner sm"></span> Working…</span>
        {:else if c.action && (c.updateAvailable || c.source === "missing")}
          <button class="btn sm" class:primary={c.action === "update"} disabled={!!updates.running || !!busy} onclick={() => runUpdates([c])}>
            {c.actionLabel ?? "Update"}
          </button>
        {:else if st}
          <span class="pill {st.kind}">
            {#if st.kind === "ok"}<Icon name="check" size={12} stroke={2.6} />{/if}
            {st.text}
          </span>
        {/if}
      </div>
    </div>
  {/each}

  {#if updates.log.length}
    <div class="log">
      <button class="log-head" onclick={() => (updates.logOpen = !updates.logOpen)}>
        {#if updates.running}<span class="spinner sm"></span>{/if}
        <span>Output</span>
        <Icon name="chevron" size={13} class={updates.logOpen ? "flip" : ""} />
      </button>
      {#if updates.logOpen}
        <pre bind:this={logEl} transition:slide={{ duration: 150 }}>{updates.log.join("\n")}</pre>
      {/if}
    </div>
  {/if}

  <label class="auto">
    <div class="grow">
      <strong>Check for updates automatically</strong>
      <small>Once a day in the background; you'll get a notice — nothing installs without your click.</small>
    </div>
    <input type="checkbox" class="switch" bind:checked={settings.autoCheckUpdates} />
  </label>
</section>

<style>
  .upd {
    padding: 6px 18px 4px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 0 8px;
  }
  h3 {
    font-size: 12px;
    font-weight: 650;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-3);
  }
  .when {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-3);
    margin-top: 2px;
  }
  .head-btns {
    display: flex;
    gap: 6px;
  }
  .busy,
  .err {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--warning);
    padding-bottom: 8px;
  }
  .err {
    color: var(--danger);
  }
  .comp {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 14px 0;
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
  .comp.attn .tile {
    background: var(--accent-soft);
    color: var(--accent);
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
  .src {
    font-size: 10.5px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--surface-3);
    color: var(--text-2);
  }
  .role {
    font-size: 12px;
    color: var(--text-3);
    margin-top: 2px;
  }
  .ver {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 7px;
    font-size: 12px;
    min-width: 0;
  }
  .ver :global(.arrow) {
    transform: rotate(180deg);
    color: var(--text-3);
    flex: none;
  }
  .ver .new {
    color: var(--accent);
    font-weight: 600;
  }
  .path {
    margin-left: 6px;
    min-width: 0;
    flex: 1;
    text-align: left;
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path:hover {
    color: var(--text-2);
    text-decoration: underline;
  }
  .note {
    margin-top: 8px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-2);
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--surface-2);
  }
  .note.bad {
    color: var(--danger);
  }
  .pk-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }
  .pk-toggle :global(svg),
  .log-head :global(svg) {
    transition: transform 0.15s;
  }
  :global(.flip) {
    transform: rotate(180deg);
  }
  .pkgs {
    list-style: none;
    margin-top: 6px;
    border-radius: 8px;
    background: var(--surface-2);
    padding: 4px 10px;
  }
  .pkgs li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 5px 0;
    font-size: 12px;
    border-bottom: 1px solid var(--border-soft);
  }
  .pkgs li:last-child {
    border-bottom: 0;
  }
  .pkgs .mono {
    color: var(--text-3);
  }
  .pkgs b {
    color: var(--text);
    font-weight: 600;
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
  .pill.warn {
    background: color-mix(in srgb, var(--warning) 15%, transparent);
    color: var(--warning);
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
  .log {
    border-top: 1px solid var(--border-soft);
    padding: 10px 0;
  }
  .log-head {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  pre {
    margin-top: 8px;
    max-height: 200px;
    overflow: auto;
    padding: 10px 12px;
    border-radius: 9px;
    background: var(--bg-side);
    border: 1px solid var(--border);
    font-family: var(--mono);
    font-size: 11.5px;
    line-height: 1.6;
    color: var(--text-2);
    white-space: pre-wrap;
    word-break: break-word;
    user-select: text;
  }
  .auto {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 0;
    border-top: 1px solid var(--border-soft);
    cursor: pointer;
  }
  .auto strong {
    display: block;
    font-size: 13.5px;
    font-weight: 550;
  }
  .auto small {
    font-size: 12px;
    color: var(--text-3);
  }
</style>
