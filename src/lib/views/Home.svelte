<script lang="ts">
  import { untrack } from "svelte";
  import { fade } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import FormatPicker from "../components/FormatPicker.svelte";
  import RangeSlider from "../components/RangeSlider.svelte";
  import FolderRow from "../components/FolderRow.svelte";
  import { api, type VideoInfo } from "../api";
  import { settings, nav, openInBrowse, toast } from "../state.svelte";
  import { enqueueWithToast } from "../queue.svelte";
  import { modKeyLabel, shortcut } from "../platform";
  import { classifyUrl, extractUrls, fmtDuration, fmtViews, fmtDate, parseTime, isUrl, thumbFor } from "../util";

  let tab = $state<"single" | "batch">("single");

  // ---- single ----
  let url = $state("");
  let info = $state<VideoInfo | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let token = 0;
  let inputEl: HTMLInputElement | undefined = $state();

  let clipOn = $state(false);
  let clipStart = $state(0);
  let clipEnd = $state(0);
  let startText = $state("0:00");
  let endText = $state("0:00");

  let duration = $derived(info?.duration ?? 0);
  let canClip = $derived(!!info && duration > 1 && !info.isLive);
  let validUrl = $derived(isUrl(url));

  $effect(() => {
    startText = fmtDuration(clipStart);
  });
  $effect(() => {
    endText = fmtDuration(clipEnd);
  });

  // ---- batch ----
  let batchText = $state("");
  let batchUrls = $derived(extractUrls(batchText));
  let batchLists = $derived(batchUrls.filter((u) => ["channel", "playlist"].includes(classifyUrl(u))).length);

  // Hand-offs from drag & drop, the extension, or other views.
  $effect(() => {
    const u = nav.homeUrl;
    if (!u) return;
    untrack(() => {
      nav.homeUrl = null;
      tab = "single";
      url = u;
      fetchInfo(u);
    });
  });
  $effect(() => {
    const t = nav.batchText;
    if (!t) return;
    untrack(() => {
      nav.batchText = null;
      tab = "batch";
      batchText = batchText.trim() ? batchText.trim() + "\n" + t : t;
    });
  });

  async function fetchInfo(raw = url) {
    const u = raw.trim();
    info = null;
    error = null;
    if (!u) return;
    if (!isUrl(u)) {
      error = "That doesn't look like a link.";
      return;
    }
    const kind = classifyUrl(u);
    if (kind === "channel" || kind === "playlist") {
      openInBrowse(u);
      url = "";
      return;
    }
    const my = ++token;
    loading = true;
    clipOn = false;
    try {
      const r = await api.probe(u, settings.ytdlpPath, settings.cookies);
      if (my !== token) return;
      if (r.kind === "playlist") {
        openInBrowse(r.url);
        url = "";
        return;
      }
      info = r;
      clipStart = 0;
      clipEnd = Math.floor(r.duration ?? 0);
    } catch (e) {
      if (my === token) error = String(e);
    } finally {
      if (my === token) loading = false;
    }
  }

  function clear() {
    token++;
    url = "";
    info = null;
    error = null;
    loading = false;
    inputEl?.focus();
  }

  async function pasteFromClipboard() {
    try {
      const text = (await navigator.clipboard.readText()).trim();
      if (!text) return toast("Clipboard is empty");
      handleText(text);
    } catch {
      inputEl?.focus();
      toast(`Press ${shortcut("V")} to paste`);
    }
  }

  function handleText(text: string) {
    const urls = extractUrls(text);
    if (urls.length > 1) {
      tab = "batch";
      batchText = urls.join("\n");
    } else {
      tab = "single";
      url = urls[0] ?? text;
      fetchInfo(url);
    }
  }

  function onInputPaste(e: ClipboardEvent) {
    const text = e.clipboardData?.getData("text") ?? "";
    const urls = extractUrls(text);
    if (urls.length > 1) {
      e.preventDefault();
      handleText(text);
    } else if (urls.length === 1) {
      e.preventDefault();
      url = urls[0];
      fetchInfo(url);
    }
  }

  function commitTime(which: "start" | "end") {
    const t = parseTime(which === "start" ? startText : endText);
    if (t == null) {
      startText = fmtDuration(clipStart);
      endText = fmtDuration(clipEnd);
      return;
    }
    if (which === "start") clipStart = Math.max(0, Math.min(t, clipEnd - 1));
    else clipEnd = Math.min(duration, Math.max(t, clipStart + 1));
  }

  function downloadSingle() {
    const u = info?.url ?? url.trim();
    if (!isUrl(u)) return;
    const clip = clipOn && canClip ? { start: clipStart, end: clipEnd, precise: settings.preciseCuts } : undefined;
    enqueueWithToast([
      {
        url: u,
        title: info?.title,
        thumbnail: info?.thumbnail ?? thumbFor(u),
        channel: info?.channel,
        clip,
      },
    ]);
  }

  function downloadBatch() {
    if (!batchUrls.length) return;
    enqueueWithToast(
      batchUrls.map((u) => ({ url: u, allowPlaylist: ["channel", "playlist"].includes(classifyUrl(u)) })),
    );
    batchText = "";
  }

  // Ctrl+V / ⌘V anywhere on this page (outside a text field) pastes a link.
  function onWindowPaste(e: ClipboardEvent) {
    if (nav.view !== "home") return;
    const el = e.target as HTMLElement;
    if (el.closest("input, textarea, [contenteditable]")) return;
    const text = e.clipboardData?.getData("text") ?? "";
    if (extractUrls(text).length) {
      e.preventDefault();
      handleText(text);
    }
  }
</script>

<svelte:window onpaste={onWindowPaste} />

<div class="page">
  <div class="page-head">
    <div>
      <h1>Download</h1>
      <p class="sub">Paste a YouTube link — or any site yt-dlp supports.</p>
    </div>
    <div class="seg" role="tablist">
      <button role="tab" aria-selected={tab === "single"} class:on={tab === "single"} onclick={() => (tab = "single")}>
        <Icon name="link" size={15} /> Single
      </button>
      <button role="tab" aria-selected={tab === "batch"} class:on={tab === "batch"} onclick={() => (tab = "batch")}>
        <Icon name="list" size={15} /> Batch
      </button>
    </div>
  </div>

  {#if tab === "single"}
    <div class="urlbar" class:busy={loading}>
      <Icon name="link" size={18} class="lead" />
      <input
        bind:this={inputEl}
        bind:value={url}
        onpaste={onInputPaste}
        onkeydown={(e) => e.key === "Enter" && fetchInfo()}
        placeholder="https://www.youtube.com/watch?v=…"
        spellcheck="false"
        autocomplete="off"
        aria-label="Video URL" />
      {#if url}
        <button class="icon-btn" aria-label="Clear" onclick={clear}><Icon name="x" size={16} /></button>
      {/if}
      <button class="btn ghost" onclick={pasteFromClipboard}><Icon name="paste" size={16} /> Paste</button>
      <button class="btn" disabled={!validUrl || loading} onclick={() => fetchInfo()}>
        {#if loading}<span class="spinner"></span>{:else}Fetch{/if}
      </button>
      {#if loading}<div class="scan"></div>{/if}
    </div>

    {#if loading}
      <div class="card media" in:fade={{ duration: 120 }}>
        <div class="thumb skel"></div>
        <div class="meta">
          <div class="skel line" style="width:80%"></div>
          <div class="skel line" style="width:55%"></div>
          <div class="skel line sm" style="width:35%"></div>
        </div>
      </div>
    {:else if error}
      <div class="card notice error" in:fade={{ duration: 120 }}>
        <Icon name="alert" size={18} />
        <div class="grow">
          <strong>Couldn't load this link</strong>
          <p>{error}</p>
        </div>
        {#if validUrl}
          <button class="btn ghost" onclick={() => fetchInfo()}><Icon name="refresh" size={15} /> Retry</button>
          <button class="btn ghost" onclick={downloadSingle}>Download anyway</button>
        {/if}
      </div>
    {:else if info}
      <div class="card media" in:fade={{ duration: 150 }}>
        <div class="thumb">
          {#if info.thumbnail}<img src={info.thumbnail} alt="" />{/if}
          {#if info.duration}<span class="dur">{fmtDuration(info.duration)}</span>{/if}
          {#if info.isLive}<span class="dur live">LIVE</span>{/if}
        </div>
        <div class="meta">
          <h2 title={info.title}>{info.title}</h2>
          <div class="facts">
            {#if info.channel}<span>{info.channel}</span>{/if}
            {#if info.viewCount}<span>{fmtViews(info.viewCount)}</span>{/if}
            {#if info.uploadDate}<span>{fmtDate(info.uploadDate)}</span>{/if}
          </div>
          {#if info.qualities.length}
            <div class="facts small">
              Up to {info.qualities[0].height}p{info.qualities[0].fps && info.qualities[0].fps > 30 ? Math.round(info.qualities[0].fps) : ""}
            </div>
          {/if}
        </div>
      </div>
    {/if}

    {#if info || (validUrl && !loading && !error)}
      <div class="card options" in:fade={{ duration: 150 }}>
        <FormatPicker qualities={info?.qualities} />

        {#if canClip}
          <div class="clip" class:open={clipOn}>
            <label class="switch-row">
              <span class="ico"><Icon name="scissors" size={16} /></span>
              <span class="grow">
                <strong>Download a section</strong>
                <small>Cut a specific part of the video</small>
              </span>
              <input type="checkbox" class="switch" bind:checked={clipOn} />
            </label>
            {#if clipOn}
              <div class="clip-body" transition:fade={{ duration: 120 }}>
                <RangeSlider max={Math.floor(duration)} bind:start={clipStart} bind:end={clipEnd} />
                <div class="clip-inputs">
                  <label>
                    <span>Start</span>
                    <input
                      class="time"
                      bind:value={startText}
                      onblur={() => commitTime("start")}
                      onkeydown={(e) => e.key === "Enter" && commitTime("start")} />
                  </label>
                  <div class="clip-len">
                    <Icon name="clock" size={14} />
                    {fmtDuration(clipEnd - clipStart)} selected
                  </div>
                  <label>
                    <span>End</span>
                    <input
                      class="time"
                      bind:value={endText}
                      onblur={() => commitTime("end")}
                      onkeydown={(e) => e.key === "Enter" && commitTime("end")} />
                  </label>
                </div>
                <label class="check">
                  <input type="checkbox" bind:checked={settings.preciseCuts} />
                  <span>Frame-accurate cut <small>(re-encodes the edges — slower, but exact)</small></span>
                </label>
              </div>
            {/if}
          </div>
        {/if}

        <div class="foot">
          <FolderRow />
          <button class="btn primary lg" disabled={!validUrl} onclick={downloadSingle}>
            <Icon name="download" size={18} />
            {clipOn && canClip ? "Download clip" : "Download"}
          </button>
        </div>
      </div>
    {/if}

    {#if !url && !info && !loading && !error}
      <div class="hints" in:fade={{ duration: 150 }}>
        <div class="hint">
          <span class="hint-ico"><Icon name="paste" size={20} /></span>
          <strong>Paste anywhere</strong>
          <p>Press <kbd>{modKeyLabel}</kbd> <kbd>V</kbd> on this page and the link loads instantly.</p>
        </div>
        <div class="hint">
          <span class="hint-ico"><Icon name="library" size={20} /></span>
          <strong>Channels & playlists</strong>
          <p>Paste a channel or playlist link to browse and pick videos.</p>
        </div>
        <div class="hint">
          <span class="hint-ico"><Icon name="external" size={20} /></span>
          <strong>Drag from your browser</strong>
          <p>Drop a link from the address bar straight onto this window.</p>
        </div>
      </div>
    {/if}
  {:else}
    <div class="card batch">
      <textarea
        bind:value={batchText}
        placeholder={"Paste links — one per line\n\nhttps://www.youtube.com/watch?v=…\nhttps://youtu.be/…\nhttps://www.youtube.com/playlist?list=…"}
        spellcheck="false"></textarea>
      <div class="batch-meta">
        <span class="count" class:has={batchUrls.length}>
          {batchUrls.length} link{batchUrls.length === 1 ? "" : "s"} detected
        </span>
        {#if batchLists}
          <span class="muted">· {batchLists} playlist/channel link{batchLists === 1 ? "" : "s"} will download in full</span>
        {/if}
        {#if batchText}
          <button class="btn ghost sm" onclick={() => (batchText = "")}>Clear</button>
        {/if}
      </div>
    </div>
    <div class="card options">
      <FormatPicker />
      <div class="foot">
        <FolderRow />
        <button class="btn primary lg" disabled={!batchUrls.length} onclick={downloadBatch}>
          <Icon name="download" size={18} />
          Add {batchUrls.length || ""} to queue
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .urlbar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--border);
    transition:
      border-color 0.15s,
      box-shadow 0.15s;
    overflow: hidden;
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
    height: 38px;
    border: 0;
    background: none;
    font-size: 15px;
    padding: 0 4px;
    outline: none;
  }
  .scan {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
    width: 30%;
    background: linear-gradient(90deg, transparent, var(--accent), transparent);
    animation: scan 1.1s ease-in-out infinite;
  }
  @keyframes scan {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }

  .media {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 18px;
    padding: 14px;
  }
  .thumb {
    position: relative;
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    background: var(--surface-3);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .dur {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 2px 6px;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.78);
    color: #fff;
    font-size: 11.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .dur.live {
    background: var(--danger);
  }
  .meta {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding-top: 2px;
  }
  .meta h2 {
    font-size: 17px;
    line-height: 1.35;
    font-weight: 600;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 0;
    color: var(--text-2);
    font-size: 13px;
  }
  .facts span + span::before {
    content: "·";
    margin: 0 7px;
    color: var(--text-3);
  }
  .facts.small {
    font-size: 12px;
    color: var(--text-3);
  }
  .skel.line {
    height: 14px;
    border-radius: 6px;
  }
  .skel.line.sm {
    height: 11px;
  }

  .options {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .clip {
    border-top: 1px solid var(--border);
    padding-top: 14px;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }
  .switch-row .ico {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: var(--surface-3);
    color: var(--text-2);
    flex: none;
  }
  .clip.open .ico {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .switch-row strong {
    display: block;
    font-size: 13.5px;
    font-weight: 600;
  }
  .switch-row small {
    color: var(--text-3);
    font-size: 12px;
  }
  .clip-body {
    margin-top: 14px;
    padding: 14px;
    border-radius: 12px;
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .clip-inputs {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
  }
  .clip-inputs label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .clip-inputs label:last-child {
    align-items: flex-end;
  }
  .time {
    width: 96px;
    text-align: center;
    font-variant-numeric: tabular-nums;
    font-size: 14px;
  }
  .clip-len {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
    font-size: 12.5px;
    padding-bottom: 8px;
  }

  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    border-top: 1px solid var(--border);
    padding-top: 16px;
  }

  .hints {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 6px;
  }
  .hint {
    padding: 18px;
    border-radius: var(--r-lg);
    border: 1px dashed var(--border-strong);
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 1.5;
  }
  .hint strong {
    display: block;
    color: var(--text);
    font-size: 13.5px;
    margin: 10px 0 4px;
  }
  .hint-ico {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .batch {
    padding: 4px;
  }
  .batch textarea {
    width: 100%;
    min-height: 200px;
    resize: vertical;
    border: 0;
    background: none;
    padding: 14px;
    font-family: var(--mono);
    font-size: 12.5px;
    line-height: 1.7;
    outline: none;
  }
  .batch-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px 10px;
    border-top: 1px solid var(--border);
    font-size: 12.5px;
  }
  .batch-meta .count {
    color: var(--text-3);
    font-weight: 500;
  }
  .batch-meta .count.has {
    color: var(--success);
  }
  .batch-meta .btn {
    margin-left: auto;
  }
  .muted {
    color: var(--text-3);
  }

  @media (max-width: 900px) {
    .media {
      grid-template-columns: 200px 1fr;
    }
    .hints {
      grid-template-columns: 1fr;
    }
  }
</style>
