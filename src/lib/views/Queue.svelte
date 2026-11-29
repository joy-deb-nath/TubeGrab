<script lang="ts">
  import { flip } from "svelte/animate";
  import { fade } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import { api } from "../api";
  import { settings, go } from "../state.svelte";
  import { queue, cancelJob, retryJob, removeJob, clearFinished, cancelAll, fileLabel, type Job } from "../queue.svelte";
  import { fmtBytes, fmtEta, fmtDuration } from "../util";

  const order: Record<Job["status"], number> = { running: 0, queued: 1, error: 2, cancelled: 2, done: 2 };

  let sorted = $derived(
    queue.jobs.slice().sort((a, b) => {
      const d = order[a.status] - order[b.status];
      if (d) return d;
      if (a.status === "queued") return a.addedAt - b.addedAt;
      return (b.finishedAt ?? b.addedAt) - (a.finishedAt ?? a.addedAt);
    }),
  );
  let counts = $derived({
    running: queue.jobs.filter((j) => j.status === "running").length,
    queued: queue.jobs.filter((j) => j.status === "queued").length,
    done: queue.jobs.filter((j) => j.status === "done").length,
    failed: queue.jobs.filter((j) => j.status === "error").length,
  });
  let totalSpeed = $derived(queue.jobs.reduce((a, j) => a + (j.status === "running" ? (j.speed ?? 0) : 0), 0));
  let finished = $derived(queue.jobs.length - counts.running - counts.queued);

  function fmtLabel(j: Job) {
    const o = j.opts;
    if (o.mode === "audio") return o.audioFormat.toUpperCase();
    return `${o.quality === "best" ? "Best" : o.quality + "p"} ${o.videoFormat.toUpperCase()}`;
  }

  function statusLine(j: Job): string {
    switch (j.status) {
      case "queued":
        return "Waiting…";
      case "running": {
        const parts: string[] = [];
        if (j.count && j.index) parts.push(`${j.index} of ${j.count}`);
        if (j.phase) parts.push(j.phase + "…");
        else {
          if (j.stream === "audio" && j.opts.mode === "video") parts.push("Audio");
          if (j.progress != null) parts.push(`${Math.floor(j.progress * 100)}%`);
          if (j.total) parts.push(`${fmtBytes(j.downloaded)} / ${fmtBytes(j.total)}`);
          if (j.speed) parts.push(`${fmtBytes(j.speed)}/s`);
          if (j.eta) parts.push(fmtEta(j.eta));
        }
        return parts.join("  ·  ") || "Starting…";
      }
      case "done":
        return fileLabel(j) || "Done";
      case "cancelled":
        return j.error ?? "Cancelled";
      case "error":
        return j.error ?? "Failed";
    }
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Queue</h1>
      <p class="sub">
        {#if counts.running}
          {counts.running} downloading{counts.queued ? `, ${counts.queued} waiting` : ""}{totalSpeed ? ` · ${fmtBytes(totalSpeed)}/s` : ""}
        {:else if counts.queued}
          {counts.queued} waiting
        {:else}
          {counts.done} completed{counts.failed ? ` · ${counts.failed} failed` : ""}
        {/if}
      </p>
    </div>
    <div class="actions">
      <button class="btn ghost" onclick={() => api.revealPath(settings.outputDir)}><Icon name="folder" size={15} /> Open folder</button>
      {#if counts.running + counts.queued > 1}
        <button class="btn ghost" onclick={cancelAll}><Icon name="stop" size={14} /> Cancel all</button>
      {/if}
      {#if finished}
        <button class="btn ghost" onclick={clearFinished}><Icon name="trash" size={15} /> Clear finished</button>
      {/if}
    </div>
  </div>

  {#if !queue.jobs.length}
    <div class="empty" in:fade={{ duration: 150 }}>
      <div class="art"><Icon name="queue" size={28} stroke={1.6} /></div>
      <h3>No downloads yet</h3>
      <p>Anything you download shows up here with live progress.</p>
      <button class="btn primary" onclick={() => go("home")}><Icon name="download" size={16} /> Start a download</button>
    </div>
  {:else}
    <div class="jobs">
      {#each sorted as j (j.id)}
        <div class="job card {j.status}" animate:flip={{ duration: 200 }}>
          <div class="thumb">
            {#if j.thumbnail}<img src={j.thumbnail} alt="" loading="lazy" />{/if}
            <span class="kind" title={j.opts.mode === "audio" ? "Audio" : "Video"}>
              <Icon name={j.opts.mode === "audio" ? "music" : "video"} size={12} stroke={2.4} />
            </span>
          </div>
          <div class="body">
            <div class="top">
              <div class="title" title={j.title}>{j.title}</div>
              <div class="badges">
                {#if j.clip}<span class="badge"><Icon name="scissors" size={11} /> {fmtDuration(j.clip.start)}–{fmtDuration(j.clip.end)}</span>{/if}
                {#if j.allowPlaylist}<span class="badge">Playlist</span>{/if}
                <span class="badge">{fmtLabel(j)}</span>
              </div>
            </div>
            {#if j.status === "running" || j.status === "queued"}
              <div class="bar" class:indet={j.status === "running" && (j.progress == null || !!j.phase)} class:wait={j.status === "queued"}>
                <div class="fill" style="width:{(j.progress ?? 0) * 100}%"></div>
              </div>
            {/if}
            <div class="status" title={j.status === "error" ? j.error : undefined}>
              {#if j.status === "done"}<Icon name="check" size={13} stroke={2.6} class="ok" />{/if}
              {#if j.status === "error"}<Icon name="alert" size={13} class="bad" />{/if}
              <span>{statusLine(j)}</span>
            </div>
          </div>
          <div class="acts">
            {#if j.status === "done" && j.files.length}
              <button class="icon-btn" title="Play" aria-label="Open file" onclick={() => api.openPath(j.files[j.files.length - 1])}>
                <Icon name="play" size={15} />
              </button>
              <button class="icon-btn" title="Show in folder" aria-label="Show in folder" onclick={() => api.revealPath(j.files[j.files.length - 1])}>
                <Icon name="folder" size={15} />
              </button>
            {/if}
            {#if j.status === "running" || j.status === "queued"}
              <button class="icon-btn" title="Cancel" aria-label="Cancel" onclick={() => cancelJob(j.id)}><Icon name="x" size={16} /></button>
            {:else}
              {#if j.status !== "done"}
                <button class="icon-btn" title="Retry" aria-label="Retry" onclick={() => retryJob(j.id)}><Icon name="refresh" size={15} /></button>
              {/if}
              <button class="icon-btn" title="Remove from list" aria-label="Remove" onclick={() => removeJob(j.id)}><Icon name="trash" size={15} /></button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .actions {
    display: flex;
    gap: 6px;
  }
  .jobs {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 24px;
  }
  .job {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px 10px 10px;
  }
  .job.running {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .thumb {
    position: relative;
    width: 112px;
    height: 63px;
    border-radius: 8px;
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
  .job.done .thumb img,
  .job.error .thumb img,
  .job.cancelled .thumb img {
    filter: saturate(0.85);
  }
  .kind {
    position: absolute;
    left: 5px;
    bottom: 5px;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.72);
    color: #fff;
  }
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-size: 13.5px;
    font-weight: 550;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badges {
    display: flex;
    gap: 4px;
    flex: none;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--surface-3);
    color: var(--text-2);
    letter-spacing: 0.01em;
  }
  .bar {
    height: 5px;
    border-radius: 99px;
    background: var(--surface-3);
    overflow: hidden;
    position: relative;
  }
  .fill {
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    transition: width 0.25s linear;
  }
  .bar.wait .fill {
    width: 0 !important;
  }
  .bar.indet .fill {
    position: absolute;
    width: 35% !important;
    animation: indet 1.2s ease-in-out infinite;
  }
  @keyframes indet {
    from {
      left: -35%;
    }
    to {
      left: 100%;
    }
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    min-width: 0;
  }
  .status span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .job.running .status {
    color: var(--text-2);
  }
  .job.error .status {
    color: var(--danger);
  }
  .status :global(.ok) {
    color: var(--success);
    flex: none;
  }
  .status :global(.bad) {
    flex: none;
  }
  .acts {
    display: flex;
    gap: 2px;
    flex: none;
  }

  .empty {
    margin: 60px auto 0;
    text-align: center;
    color: var(--text-2);
    font-size: 13px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .empty h3 {
    color: var(--text);
    font-size: 16px;
  }
  .empty .btn {
    margin-top: 12px;
  }
  .art {
    width: 64px;
    height: 64px;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
    margin-bottom: 8px;
  }
</style>
