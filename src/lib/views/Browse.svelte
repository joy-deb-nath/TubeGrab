<script lang="ts">
  import { untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { fly, fade } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import FormatPicker from "../components/FormatPicker.svelte";
  import { api, type Entry } from "../api";
  import { settings, nav } from "../state.svelte";
  import { enqueueWithToast } from "../queue.svelte";
  import { classifyUrl, splitChannelUrl, fmtDuration, fmtViews, fmtDate, isUrl, uid, type ChannelTab } from "../util";

  const ROW = 72;
  const TABS: { id: ChannelTab; label: string }[] = [
    { id: "videos", label: "Videos" },
    { id: "shorts", label: "Shorts" },
    { id: "streams", label: "Live" },
    { id: "playlists", label: "Playlists" },
  ];

  let input = $state("");
  let currentUrl = $state("");
  let base = $state<string | null>(null);
  let tab = $state<ChannelTab>("videos");
  let stack = $state<string[]>([]);

  let entries = $state.raw<Entry[]>([]);
  let info = $state<{ title: string | null; channel: string | null }>({ title: null, channel: null });
  let loading = $state(false);
  let error = $state<string | null>(null);
  let listingId = "";

  const selected = new SvelteSet<string>();
  let lastIdx = -1;
  let query = $state("");
  let sort = $state<"default" | "oldest" | "views" | "longest" | "shortest" | "title">("default");
  let showFormat = $state(false);

  // virtual list
  let scroller: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewH = $state(600);

  const selectable = (e: Entry) => !e.isPlaylist && e.liveStatus !== "is_upcoming";

  let visible = $derived.by(() => {
    const q = query.trim().toLowerCase();
    let list = q ? entries.filter((e) => e.title.toLowerCase().includes(q)) : entries.slice();
    switch (sort) {
      case "oldest":
        list.reverse();
        break;
      case "views":
        list.sort((a, b) => (b.viewCount ?? -1) - (a.viewCount ?? -1));
        break;
      case "longest":
        list.sort((a, b) => (b.duration ?? -1) - (a.duration ?? -1));
        break;
      case "shortest":
        list.sort((a, b) => (a.duration ?? Infinity) - (b.duration ?? Infinity));
        break;
      case "title":
        list.sort((a, b) => a.title.localeCompare(b.title));
        break;
    }
    return list;
  });

  let range = $derived.by(() => {
    const start = Math.max(0, Math.floor(scrollTop / ROW) - 6);
    const end = Math.min(visible.length, Math.ceil((scrollTop + viewH) / ROW) + 6);
    return { start, end };
  });
  let windowed = $derived(visible.slice(range.start, range.end));

  let selectableVisible = $derived(visible.filter(selectable));
  let allSelected = $derived(selectableVisible.length > 0 && selectableVisible.every((e) => selected.has(e.id)));
  let someSelected = $derived(!allSelected && selectableVisible.some((e) => selected.has(e.id)));
  let selectedEntries = $derived(entries.filter((e) => selected.has(e.id)));
  let selectedDuration = $derived(selectedEntries.reduce((a, e) => a + (e.duration ?? 0), 0));
  let hasPlaylists = $derived(entries.some((e) => e.isPlaylist));
  let noun = $derived(hasPlaylists ? "items" : tab === "shorts" && base ? "shorts" : "videos");

  let formatLabel = $derived(
    settings.mode === "video"
      ? `${settings.quality === "best" ? "Best" : settings.quality + "p"} · ${settings.videoFormat.toUpperCase()}`
      : `${settings.audioFormat.toUpperCase()}${["mp3", "m4a", "opus"].includes(settings.audioFormat) ? " · " + (settings.audioQuality === "0" ? "best" : settings.audioQuality.replace("K", "k")) : ""}`,
  );

  $effect(() => {
    const u = nav.browseUrl;
    if (!u) return;
    untrack(() => {
      nav.browseUrl = null;
      stack = [];
      input = u;
      load(u);
    });
  });

  function stop() {
    if (loading && listingId) api.cancel(listingId);
  }

  async function load(raw: string) {
    let url = raw.trim();
    if (!isUrl(url)) {
      error = "Paste a channel or playlist link.";
      return;
    }
    stop();
    const ch = classifyUrl(url) === "channel" ? splitChannelUrl(url) : null;
    if (ch) {
      base = ch.base;
      tab = ch.tab ?? "videos";
      url = `${ch.base}/${tab}`;
    } else {
      base = null;
    }
    const id = uid();
    listingId = id;
    currentUrl = url;
    entries = [];
    selected.clear();
    lastIdx = -1;
    query = "";
    sort = "default";
    error = null;
    info = { title: null, channel: null };
    loading = true;
    scroller?.scrollTo({ top: 0 });
    const seen = new Set<string>();
    try {
      await api.listEntries(id, url, settings.ytdlpPath, settings.cookies, (e) => {
        if (listingId !== id) return;
        if (e.type === "info") info = { title: e.title, channel: e.channel };
        else {
          const fresh = e.items.filter((x) => !seen.has(x.id) && (seen.add(x.id), true));
          entries = entries.concat(fresh);
        }
      });
    } catch (e) {
      if (listingId === id) error = String(e);
    } finally {
      if (listingId === id) loading = false;
    }
  }

  function switchTab(t: ChannelTab) {
    if (!base || (t === tab && entries.length)) return;
    stack = [];
    load(`${base}/${t}`);
  }

  function openPlaylist(e: Entry) {
    stack = [...stack, currentUrl];
    load(e.url);
  }

  function back() {
    const prev = stack[stack.length - 1];
    if (!prev) return;
    stack = stack.slice(0, -1);
    load(prev);
  }

  function toggle(e: Entry, idx: number, ev: MouseEvent) {
    if (e.isPlaylist) return openPlaylist(e);
    if (!selectable(e)) return;
    const on = !selected.has(e.id);
    if (ev.shiftKey && lastIdx >= 0) {
      const [a, b] = lastIdx < idx ? [lastIdx, idx] : [idx, lastIdx];
      for (let i = a; i <= b; i++) {
        const x = visible[i];
        if (x && selectable(x)) on ? selected.add(x.id) : selected.delete(x.id);
      }
    } else {
      on ? selected.add(e.id) : selected.delete(e.id);
    }
    lastIdx = idx;
  }

  function toggleAll() {
    if (allSelected) for (const e of selectableVisible) selected.delete(e.id);
    else for (const e of selectableVisible) selected.add(e.id);
  }

  function download(list: Entry[]) {
    if (!list.length) return;
    enqueueWithToast(
      list.map((e) => ({ url: e.url, title: e.title, thumbnail: e.thumbnail, channel: info.channel })),
    );
    for (const e of list) selected.delete(e.id);
    showFormat = false;
  }

  function onScroll() {
    scrollTop = scroller?.scrollTop ?? 0;
  }

  function onKey(e: KeyboardEvent) {
    if (nav.view !== "browse") return;
    const inField = (e.target as HTMLElement).closest("input, textarea, select");
    if (e.key === "Escape") {
      if (showFormat) showFormat = false;
      else selected.clear();
    } else if (e.key === "a" && (e.ctrlKey || e.metaKey) && !inField && entries.length) {
      e.preventDefault();
      for (const x of selectableVisible) selected.add(x.id);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="page browse">
  <div class="page-head">
    <div>
      <h1>Channels & Playlists</h1>
      <p class="sub">Browse every upload, pick what you want, download in one go.</p>
    </div>
  </div>

  <form
    class="urlbar"
    onsubmit={(e) => {
      e.preventDefault();
      stack = [];
      load(input);
    }}>
    <Icon name="search" size={17} class="lead" />
    <input
      bind:value={input}
      placeholder="https://www.youtube.com/@channel  or  …/playlist?list=…"
      spellcheck="false"
      autocomplete="off"
      aria-label="Channel or playlist URL" />
    {#if loading}
      <button type="button" class="btn ghost" onclick={stop}><Icon name="stop" size={14} /> Stop</button>
    {/if}
    <button class="btn" disabled={!input.trim()}>Load</button>
  </form>

  {#if currentUrl}
    <div class="list-head">
      <div class="title-block">
        {#if stack.length}
          <button class="icon-btn" aria-label="Back" onclick={back}><Icon name="back" size={17} /></button>
        {/if}
        <div class="titles">
          <h2>
            {#if base && !stack.length}{info.channel ?? info.title?.replace(/ - \w+$/, "") ?? "Channel"}{:else}{info.title ?? "Playlist"}{/if}
          </h2>
          <span class="count">
            {#if loading}<span class="spinner sm"></span> Loading… {entries.length.toLocaleString()} {noun}
            {:else}{entries.length.toLocaleString()} {noun}{/if}
          </span>
        </div>
      </div>
      {#if base && !stack.length}
        <div class="tabs">
          {#each TABS as t (t.id)}
            <button class:on={tab === t.id} onclick={() => switchTab(t.id)}>{t.label}</button>
          {/each}
        </div>
      {/if}
    </div>

    {#if error && !entries.length}
      <div class="card notice error">
        <Icon name="alert" size={18} />
        <div class="grow">
          <strong>Couldn't load this list</strong>
          <p>{error}</p>
        </div>
        <button class="btn ghost" onclick={() => load(currentUrl)}><Icon name="refresh" size={15} /> Retry</button>
      </div>
    {:else}
      <div class="toolbar">
        <label class="check-all" class:disabled={!selectableVisible.length}>
          <input type="checkbox" checked={allSelected} indeterminate={someSelected} onchange={toggleAll} disabled={!selectableVisible.length} />
          <span>{selected.size ? `${selected.size} selected` : "Select all"}</span>
        </label>
        <div class="filter">
          <Icon name="search" size={15} />
          <input bind:value={query} placeholder="Filter by title" aria-label="Filter" />
          {#if query}<button class="icon-btn xs" aria-label="Clear filter" onclick={() => (query = "")}><Icon name="x" size={13} /></button>{/if}
        </div>
        <select bind:value={sort} aria-label="Sort">
          <option value="default">{base ? "Newest first" : "Playlist order"}</option>
          <option value="oldest">{base ? "Oldest first" : "Reversed"}</option>
          <option value="views">Most viewed</option>
          <option value="longest">Longest</option>
          <option value="shortest">Shortest</option>
          <option value="title">Title A–Z</option>
        </select>
      </div>

      <div class="list card" bind:this={scroller} bind:clientHeight={viewH} onscroll={onScroll}>
        {#if !entries.length && loading}
          {#each Array(6) as _, i (i)}
            <div class="row skel-row" style="top:{i * ROW}px">
              <span class="cb-space"></span>
              <div class="thumb skel"></div>
              <div class="info"><div class="skel line" style="width:{70 - i * 6}%"></div><div class="skel line sm" style="width:30%"></div></div>
            </div>
          {/each}
        {:else if !visible.length}
          <div class="empty">{query ? "No matches." : "Nothing here."}</div>
        {/if}
        <div class="spacer" style="height:{visible.length * ROW}px">
          {#each windowed as e, k (e.id)}
            {@const idx = range.start + k}
            {@const sel = selected.has(e.id)}
            <div
              class="row"
              class:sel
              class:pl={e.isPlaylist}
              class:dim={!selectable(e) && !e.isPlaylist}
              style="transform:translateY({idx * ROW}px)"
              role="option"
              aria-selected={sel}
              tabindex="-1"
              onclick={(ev) => toggle(e, idx, ev)}
              onkeydown={(ev) => ev.key === " " && toggle(e, idx, ev as unknown as MouseEvent)}>
              {#if e.isPlaylist}
                <span class="cb-space"><Icon name="library" size={16} /></span>
              {:else}
                <span class="cb" class:on={sel} aria-hidden="true"><Icon name="check" size={12} stroke={3} /></span>
              {/if}
              <div class="thumb">
                {#if e.thumbnail}<img src={e.thumbnail} alt="" loading="lazy" decoding="async" />{/if}
                {#if e.duration}<span class="dur">{fmtDuration(e.duration)}</span>{/if}
                {#if e.liveStatus === "is_live"}<span class="dur live">LIVE</span>{/if}
                {#if e.liveStatus === "is_upcoming"}<span class="dur">SOON</span>{/if}
              </div>
              <div class="info">
                <div class="t" title={e.title}>{e.title}</div>
                <div class="m">
                  {#if e.isPlaylist}<span>Playlist — click to open</span>{/if}
                  {#if e.viewCount != null}<span>{fmtViews(e.viewCount)}</span>{/if}
                  {#if e.uploadDate}<span>{fmtDate(e.uploadDate)}</span>{/if}
                </div>
              </div>
              <div class="row-actions">
                <button class="icon-btn" title="Open on YouTube" aria-label="Open on YouTube" onclick={(ev) => (ev.stopPropagation(), api.openUrl(e.url))}>
                  <Icon name="external" size={15} />
                </button>
                {#if selectable(e)}
                  <button class="icon-btn" title="Download now" aria-label="Download now" onclick={(ev) => (ev.stopPropagation(), download([e]))}>
                    <Icon name="download" size={15} />
                  </button>
                {:else if e.isPlaylist}
                  <Icon name="chevron" size={16} class="chev" />
                {/if}
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  {:else}
    <div class="intro" in:fade={{ duration: 150 }}>
      <div class="intro-art"><Icon name="library" size={30} stroke={1.6} /></div>
      <h3>Paste a channel or playlist</h3>
      <p>Works with <code>youtube.com/@handle</code>, <code>/channel/…</code>, and <code>playlist?list=…</code> links. Videos stream in as they're found.</p>
    </div>
  {/if}

  {#if selected.size}
    <div class="dlbar" transition:fly={{ y: 24, duration: 180 }}>
      {#if showFormat}
        <div class="pop card" transition:fly={{ y: 8, duration: 140 }}>
          <FormatPicker />
        </div>
      {/if}
      <div class="dl-info">
        <strong>{selected.size} selected</strong>
        {#if selectedDuration}<span>{fmtDuration(selectedDuration)} total</span>{/if}
      </div>
      <button class="btn ghost sm" onclick={() => selected.clear()}>Clear</button>
      <button class="fmt" class:open={showFormat} onclick={() => (showFormat = !showFormat)}>
        <Icon name={settings.mode === "video" ? "video" : "music"} size={15} />
        {formatLabel}
        <Icon name="chevron" size={14} />
      </button>
      <button class="btn primary" onclick={() => download(selectedEntries)}>
        <Icon name="download" size={16} /> Download {selected.size}
      </button>
    </div>
  {/if}
</div>

<style>
  .browse {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-bottom: 20px;
  }
  .urlbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 6px 14px;
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--border);
    flex: none;
  }
  .urlbar:focus-within {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
    box-shadow: 0 0 0 4px var(--accent-soft);
  }
  .urlbar :global(.lead) {
    color: var(--text-3);
    flex: none;
  }
  .urlbar input {
    flex: 1;
    min-width: 0;
    height: 36px;
    border: 0;
    background: none;
    font-size: 14.5px;
    outline: none;
    padding: 0 4px;
  }

  .list-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    margin-top: 6px;
    flex: none;
  }
  .title-block {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .titles h2 {
    font-size: 18px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .count {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--text-3);
    margin-top: 2px;
  }
  .tabs {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: var(--surface-2);
    flex: none;
  }
  .tabs button {
    padding: 6px 12px;
    border-radius: 7px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-2);
  }
  .tabs button:hover {
    color: var(--text);
  }
  .tabs button.on {
    background: var(--surface-elev);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
  }
  .check-all {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 12px;
    height: 36px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    background: var(--surface);
    border: 1px solid var(--border);
    min-width: 140px;
  }
  .check-all.disabled {
    opacity: 0.5;
    cursor: default;
  }
  .filter {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 6px 0 12px;
    border-radius: 9px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text-3);
  }
  .filter:focus-within {
    border-color: var(--border-strong);
  }
  .filter input {
    flex: 1;
    border: 0;
    background: none;
    outline: none;
    height: 100%;
    padding: 0;
    font-size: 13px;
  }
  .toolbar select {
    height: 36px;
  }

  .list {
    position: relative;
    flex: 1;
    min-height: 200px;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 0;
    contain: strict;
  }
  .spacer {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 72px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 12px 0 14px;
    cursor: pointer;
    border-bottom: 1px solid var(--border-soft);
    outline: none;
  }
  .skel-row {
    position: absolute;
  }
  .row:hover {
    background: var(--surface-2);
  }
  .row.sel {
    background: var(--accent-soft);
  }
  .row.dim {
    opacity: 0.5;
    cursor: default;
  }
  .cb,
  .cb-space {
    width: 20px;
    height: 20px;
    flex: none;
    display: grid;
    place-items: center;
    color: var(--text-3);
  }
  .cb {
    border-radius: 6px;
    border: 1.5px solid var(--border-strong);
    color: transparent;
    transition:
      background 0.1s,
      border-color 0.1s;
  }
  .row:hover .cb {
    border-color: var(--text-3);
  }
  .cb.on {
    background: var(--accent);
    border-color: var(--accent) !important;
    color: #fff;
  }
  .thumb {
    position: relative;
    width: 96px;
    height: 54px;
    border-radius: 7px;
    overflow: hidden;
    background: var(--surface-3);
    flex: none;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .dur {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 1px 4px;
    border-radius: 4px;
    background: rgba(0, 0, 0, 0.8);
    color: #fff;
    font-size: 10.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .dur.live {
    background: var(--danger);
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .t {
    font-size: 13.5px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .m {
    display: flex;
    font-size: 12px;
    color: var(--text-3);
  }
  .m span + span::before {
    content: "·";
    margin: 0 6px;
  }
  .row-actions {
    display: flex;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.1s;
  }
  .row:hover .row-actions,
  .row.pl .row-actions {
    opacity: 1;
  }
  .row-actions :global(.chev) {
    transform: rotate(-90deg);
    color: var(--text-3);
    margin: 0 6px;
  }
  .skel.line {
    height: 12px;
    border-radius: 5px;
  }
  .skel.line.sm {
    height: 10px;
  }
  .empty {
    padding: 40px;
    text-align: center;
    color: var(--text-3);
  }

  .intro {
    margin: 40px auto 0;
    max-width: 420px;
    text-align: center;
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.6;
  }
  .intro-art {
    width: 64px;
    height: 64px;
    border-radius: 18px;
    margin: 0 auto 14px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .intro h3 {
    color: var(--text);
    font-size: 16px;
    margin-bottom: 6px;
  }
  code {
    font-family: var(--mono);
    font-size: 11.5px;
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--surface-3);
  }

  .dlbar {
    position: absolute;
    left: 50%;
    bottom: 22px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 16px;
    border-radius: 14px;
    background: var(--surface-elev);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-lg);
    z-index: 20;
    white-space: nowrap;
  }
  .dl-info {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
    margin-right: 4px;
  }
  .dl-info strong {
    font-size: 13px;
  }
  .dl-info span {
    font-size: 11.5px;
    color: var(--text-3);
  }
  .fmt {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 10px;
    border-radius: 9px;
    font-size: 12.5px;
    font-weight: 500;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .fmt:hover,
  .fmt.open {
    border-color: var(--border-strong);
    background: var(--surface-3);
  }
  .pop {
    position: absolute;
    bottom: calc(100% + 10px);
    right: 0;
    width: 460px;
    padding: 16px;
    box-shadow: var(--shadow-lg);
    white-space: normal;
  }
</style>
