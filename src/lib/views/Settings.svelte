<script lang="ts">
  import Icon from "../Icon.svelte";
  import FolderRow from "../components/FolderRow.svelte";
  import Updates from "../components/Updates.svelte";
  import { checkUpdates } from "../updates.svelte";
  import { api } from "../api";
  import { settings, tools, checkTools, resetSettings, toast, openSetup } from "../state.svelte";
  import { isMac } from "../platform";
  import { getVersion } from "@tauri-apps/api/app";

  const REPO = "https://github.com/joy-deb-nath/TubeGrab";
  let version = $state("");
  getVersion().then((v) => (version = v)).catch(() => {});

  const TEMPLATES = [
    { v: "%(title)s.%(ext)s", label: "Title" },
    { v: "%(title)s [%(id)s].%(ext)s", label: "Title [id]" },
    { v: "%(uploader)s - %(title)s.%(ext)s", label: "Channel - Title" },
    { v: "%(upload_date>%Y-%m-%d)s %(title)s.%(ext)s", label: "Date Title" },
    { v: "%(uploader)s/%(title)s.%(ext)s", label: "Channel folder" },
  ];
  const BROWSERS = [
    { v: "", label: "Don't use cookies" },
    ...(isMac ? [{ v: "safari", label: "Safari" }] : []),
    { v: "firefox", label: "Firefox" },
    { v: "edge", label: "Microsoft Edge" },
    { v: "chrome", label: "Google Chrome" },
    { v: "brave", label: "Brave" },
    { v: "opera", label: "Opera" },
    { v: "vivaldi", label: "Vivaldi" },
  ];

  const sample = `tubegrab://open?url=${encodeURIComponent("https://www.youtube.com/watch?v=…")}`;

  function copy(text: string) {
    navigator.clipboard.writeText(text).then(
      () => toast("Copied", "success"),
      () => toast("Couldn't copy", "error"),
    );
  }
</script>

<div class="page settings">
  <div class="page-head">
    <div>
      <h1>Settings</h1>
      <p class="sub">Changes save automatically.</p>
    </div>
    <button class="btn ghost" onclick={resetSettings}><Icon name="refresh" size={15} /> Reset to defaults</button>
  </div>

  <section class="card">
    <h3>Downloads</h3>
    <div class="field">
      <div class="lbl"><strong>Save to</strong><small>Where finished files go</small></div>
      <FolderRow />
    </div>
    <div class="field col">
      <div class="lbl"><strong>File name</strong><small>yt-dlp output template</small></div>
      <div class="tpl">
        <input class="mono" bind:value={settings.filenameTemplate} spellcheck="false" />
        <div class="chips">
          {#each TEMPLATES as t (t.v)}
            <button class="chip sm" class:on={settings.filenameTemplate === t.v} onclick={() => (settings.filenameTemplate = t.v)}>{t.label}</button>
          {/each}
        </div>
      </div>
    </div>
    <div class="field">
      <div class="lbl"><strong>Simultaneous downloads</strong><small>How many run at once</small></div>
      <div class="stepper">
        <button aria-label="Fewer" onclick={() => (settings.concurrency = Math.max(1, settings.concurrency - 1))}>−</button>
        <span>{settings.concurrency}</span>
        <button aria-label="More" onclick={() => (settings.concurrency = Math.min(8, settings.concurrency + 1))}>+</button>
      </div>
    </div>
    <div class="field">
      <div class="lbl"><strong>Speed limit</strong><small>e.g. <code>5M</code> or <code>500K</code> per download — blank for unlimited</small></div>
      <input class="short mono" bind:value={settings.rateLimit} placeholder="Unlimited" spellcheck="false" />
    </div>
  </section>

  <section class="card">
    <h3>Processing</h3>
    <label class="field toggle">
      <div class="lbl"><strong>Embed metadata</strong><small>Title, artist, date and chapters inside the file</small></div>
      <input type="checkbox" class="switch" bind:checked={settings.embedMetadata} />
    </label>
    <label class="field toggle">
      <div class="lbl"><strong>Embed thumbnail</strong><small>Cover art for MP4, MKV, MP3, M4A and FLAC</small></div>
      <input type="checkbox" class="switch" bind:checked={settings.embedThumbnail} />
    </label>
    <label class="field toggle">
      <div class="lbl"><strong>Embed English subtitles</strong><small>Including auto-generated, when available</small></div>
      <input type="checkbox" class="switch" bind:checked={settings.embedSubs} />
    </label>
    <label class="field toggle">
      <div class="lbl"><strong>Skip sponsor segments</strong><small>Cut sponsors, self-promo and "like & subscribe" via SponsorBlock</small></div>
      <input type="checkbox" class="switch" bind:checked={settings.sponsorblock} />
    </label>
  </section>

  <section class="card">
    <h3>Access</h3>
    <div class="field">
      <div class="lbl">
        <strong>Use browser cookies</strong>
        <small>
          For age-restricted, members-only or private videos.
          {#if isMac}Chrome-based browsers ask for Keychain access the first time; Safari needs Full Disk Access for TubeGrab (System Settings → Privacy & Security).
          {:else}Chromium browsers must be closed while downloading.{/if}
        </small>
      </div>
      <select bind:value={settings.cookies}>
        {#each BROWSERS as b (b.v)}<option value={b.v}>{b.label}</option>{/each}
      </select>
    </div>
  </section>

  <section class="card">
    <h3>Browser extension</h3>
    <label class="field toggle">
      <div class="lbl">
        <strong>Start downloads immediately</strong>
        <small>When a link arrives from the extension, queue it with your current format instead of showing a preview</small>
      </div>
      <input type="checkbox" class="switch" bind:checked={settings.extAutoStart} />
    </label>
    <div class="field col">
      <div class="lbl"><strong>Link format</strong><small>Your extension opens these to hand a video to TubeGrab</small></div>
      <div class="proto">
        <div class="proto-row"><code>tubegrab://open?url=…</code><span>Show the video in the app</span></div>
        <div class="proto-row"><code>tubegrab://download?url=…&mode=audio</code><span>Queue immediately (mode = video | audio, optional)</span></div>
        <div class="proto-row"><code>tubegrab://batch?url=…&url=…</code><span>Several links at once — opens them in Batch</span></div>
        <button class="btn ghost sm" onclick={() => copy(sample)}>Copy example</button>
      </div>
    </div>
  </section>

  <section class="card">
    <h3>Appearance</h3>
    <div class="field">
      <div class="lbl"><strong>Theme</strong></div>
      <div class="seg">
        {#each ["system", "dark", "light"] as const as t (t)}
          <button class:on={settings.theme === t} onclick={() => (settings.theme = t)}>{t[0].toUpperCase() + t.slice(1)}</button>
        {/each}
      </div>
    </div>
  </section>

  <Updates />

  <section class="card">
    <h3>Advanced</h3>
    <div class="field">
      <div class="lbl"><strong>yt-dlp location</strong><small>Leave blank to use the one on your PATH</small></div>
      <div class="tool">
        <input class="mono" bind:value={settings.ytdlpPath} placeholder="yt-dlp" spellcheck="false" onchange={() => (checkTools(), checkUpdates(false))} />
        <span class="pill" class:ok={tools.status?.ytdlp} class:bad={!tools.checking && !tools.status?.ytdlp}>
          {tools.checking ? "Checking…" : tools.status?.ytdlp ? "Found" : "Not found"}
        </span>
      </div>
    </div>
    {#if tools.status?.error}<p class="err">{tools.status.error}</p>{/if}
  </section>

  <p class="foot">
    TubeGrab {version} · free and open source (MIT) ·
    <button class="link" onclick={() => api.openUrl(REPO)}>Source code</button> ·
    <button class="link" onclick={() => api.openUrl(`${REPO}/issues`)}>Report a problem</button> ·
    <button class="link" onclick={openSetup}>Setup guide</button> ·
    powered by <button class="link" onclick={() => api.openUrl("https://github.com/yt-dlp/yt-dlp")}>yt-dlp</button>
  </p>
</div>

<style>
  .settings {
    max-width: 820px;
  }
  section {
    padding: 6px 18px;
  }
  h3 {
    font-size: 12px;
    font-weight: 650;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-3);
    padding: 12px 0 4px;
  }
  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    padding: 14px 0;
    border-top: 1px solid var(--border-soft);
  }
  h3 + .field {
    border-top: 0;
  }
  .field.col {
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
  }
  .field.toggle {
    cursor: pointer;
  }
  .lbl {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .lbl strong {
    font-size: 13.5px;
    font-weight: 550;
  }
  .lbl small {
    font-size: 12px;
    color: var(--text-3);
    line-height: 1.45;
  }
  .tpl {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .short {
    width: 140px;
  }
  .stepper {
    display: flex;
    align-items: center;
    border: 1px solid var(--border);
    border-radius: 9px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .stepper button {
    width: 34px;
    height: 32px;
    font-size: 16px;
    color: var(--text-2);
  }
  .stepper button:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .stepper span {
    width: 34px;
    text-align: center;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .proto {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .proto-row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--text-3);
  }
  code {
    font-family: var(--mono);
    font-size: 11.5px;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--surface-3);
    color: var(--text);
  }
  .proto-row code {
    align-self: flex-start;
  }
  .tool {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .tool input {
    width: 260px;
  }
  .pill {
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
  .err {
    color: var(--danger);
    font-size: 12px;
    padding-bottom: 12px;
  }
  .foot {
    text-align: center;
    color: var(--text-3);
    font-size: 12px;
    padding: 4px 0 28px;
  }
  .link {
    color: var(--accent);
    font-size: inherit;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
