<script lang="ts">
  import Icon from "../Icon.svelte";
  import { settings } from "../state.svelte";
  import type { Quality } from "../api";

  let { qualities = null }: { qualities?: Quality[] | null } = $props();

  const STANDARD = [2160, 1440, 1080, 720, 480, 360];
  const AUDIO_FORMATS = [
    { v: "mp3", hint: "Plays everywhere" },
    { v: "m4a", hint: "AAC, no re-encode" },
    { v: "opus", hint: "Smallest" },
    { v: "flac", hint: "Lossless" },
    { v: "wav", hint: "Uncompressed" },
  ] as const;
  const AUDIO_QUALITY = [
    { v: "0", label: "Best" },
    { v: "320K", label: "320k" },
    { v: "256K", label: "256k" },
    { v: "192K", label: "192k" },
    { v: "128K", label: "128k" },
  ];

  let options = $derived.by(() => {
    if (qualities?.length) {
      return qualities
        .filter((q) => q.height >= 144)
        .map((q) => ({ h: q.height, fps: q.fps && q.fps > 30 ? Math.round(q.fps) : null }));
    }
    return STANDARD.map((h) => ({ h, fps: null }));
  });

  function tag(h: number) {
    if (h >= 4320) return "8K";
    if (h >= 2160) return "4K";
    if (h >= 1440) return "2K";
    if (h >= 720) return "HD";
    return "";
  }

  let lossy = $derived(["mp3", "m4a", "opus"].includes(settings.audioFormat));
</script>

<div class="fp">
  <div class="row">
    <span class="label">Type</span>
    <div class="seg" role="radiogroup" aria-label="Download type">
      <button role="radio" aria-checked={settings.mode === "video"} class:on={settings.mode === "video"} onclick={() => (settings.mode = "video")}>
        <Icon name="video" size={16} /> Video
      </button>
      <button role="radio" aria-checked={settings.mode === "audio"} class:on={settings.mode === "audio"} onclick={() => (settings.mode = "audio")}>
        <Icon name="music" size={16} /> Audio only
      </button>
    </div>
  </div>

  {#if settings.mode === "video"}
    <div class="row">
      <span class="label">Quality</span>
      <div class="chips">
        <button class="chip" class:on={settings.quality === "best"} onclick={() => (settings.quality = "best")}>Best</button>
        {#each options as o (o.h)}
          <button class="chip" class:on={settings.quality === String(o.h)} onclick={() => (settings.quality = String(o.h))}>
            {o.h}p{#if o.fps}<sup>{o.fps}</sup>{/if}
            {#if tag(o.h)}<span class="tag">{tag(o.h)}</span>{/if}
          </button>
        {/each}
      </div>
    </div>
    <div class="row">
      <span class="label">Format</span>
      <div class="chips">
        <button class="chip" class:on={settings.videoFormat === "mp4"} onclick={() => (settings.videoFormat = "mp4")}>
          MP4 <span class="hint">Most compatible</span>
        </button>
        <button class="chip" class:on={settings.videoFormat === "mkv"} onclick={() => (settings.videoFormat = "mkv")}>
          MKV <span class="hint">Best codecs</span>
        </button>
      </div>
    </div>
  {:else}
    <div class="row">
      <span class="label">Format</span>
      <div class="chips">
        {#each AUDIO_FORMATS as a (a.v)}
          <button class="chip" class:on={settings.audioFormat === a.v} onclick={() => (settings.audioFormat = a.v)} title={a.hint}>
            {a.v.toUpperCase()}
          </button>
        {/each}
      </div>
    </div>
    {#if lossy}
      <div class="row">
        <span class="label">Bitrate</span>
        <div class="chips">
          {#each AUDIO_QUALITY as q (q.v)}
            <button class="chip" class:on={settings.audioQuality === q.v} onclick={() => (settings.audioQuality = q.v)}>{q.label}</button>
          {/each}
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .fp {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .row {
    display: grid;
    grid-template-columns: 72px 1fr;
    align-items: center;
    gap: 12px;
  }
  .label {
    font-size: 12.5px;
    color: var(--text-3);
    font-weight: 500;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  sup {
    font-size: 9px;
    margin-left: 1px;
    color: var(--text-2);
  }
  .chip.on sup {
    color: inherit;
  }
  .tag {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.02em;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--surface-3);
    color: var(--text-2);
    margin-left: 4px;
  }
  .chip.on .tag {
    background: color-mix(in srgb, var(--accent) 25%, transparent);
    color: inherit;
  }
  .hint {
    color: var(--text-3);
    font-size: 11.5px;
    margin-left: 4px;
    font-weight: 400;
  }
  .chip.on .hint {
    color: inherit;
    opacity: 0.75;
  }
</style>
