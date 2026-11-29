import { getCurrentWindow, ProgressBarStatus, UserAttentionType } from "@tauri-apps/api/window";
import { api, type DlEvent } from "./api";
import { settings, toast, go, type Mode } from "./state.svelte";
import { uid, thumbFor, basename } from "./util";

export type FormatOpts = {
  mode: Mode;
  quality: string;
  videoFormat: string;
  audioFormat: string;
  audioQuality: string;
};

export type JobStatus = "queued" | "running" | "done" | "error" | "cancelled";

export type Job = {
  id: string;
  url: string;
  title: string;
  thumbnail?: string;
  channel?: string;
  opts: FormatOpts;
  clip?: { start: number; end: number; precise: boolean };
  allowPlaylist?: boolean;
  status: JobStatus;
  phase?: string;
  progress: number | null;
  downloaded?: number | null;
  total?: number | null;
  speed?: number | null;
  eta?: number | null;
  stream?: string;
  index?: number | null;
  count?: number | null;
  files: string[];
  error?: string;
  addedAt: number;
  finishedAt?: number;
};

const KEY = "tubegrab.queue.v1";

function load(): Job[] {
  try {
    const jobs: Job[] = JSON.parse(localStorage.getItem(KEY) || "[]");
    // Anything that was in flight when the app closed is shown as interrupted.
    for (const j of jobs) {
      if (j.status === "running" || j.status === "queued") {
        j.status = "cancelled";
        j.error = "Interrupted — the app was closed";
        j.progress = null;
      }
    }
    return jobs;
  } catch {
    return [];
  }
}

export const queue = $state({ jobs: load() });

function save() {
  try {
    // Keep the history bounded so startup stays instant.
    const finished = queue.jobs.filter((j) => j.status !== "queued" && j.status !== "running");
    const keep = new Set(finished.slice(-300).map((j) => j.id));
    const list = queue.jobs.filter((j) => keep.has(j.id) || j.status === "queued" || j.status === "running");
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(list)));
  } catch {}
}

export const activeCount = () => queue.jobs.filter((j) => j.status === "running" || j.status === "queued").length;

export function currentFormat(): FormatOpts {
  return {
    mode: settings.mode,
    quality: settings.quality,
    videoFormat: settings.videoFormat,
    audioFormat: settings.audioFormat,
    audioQuality: settings.audioQuality,
  };
}

export type NewJob = {
  url: string;
  title?: string;
  thumbnail?: string | null;
  channel?: string | null;
  clip?: Job["clip"];
  allowPlaylist?: boolean;
  opts?: FormatOpts;
};

export function enqueue(items: NewJob[]): number {
  const opts = currentFormat();
  for (const it of items) {
    queue.jobs.push({
      id: uid(),
      url: it.url,
      title: it.title || it.url,
      thumbnail: it.thumbnail ?? thumbFor(it.url),
      channel: it.channel ?? undefined,
      opts: it.opts ?? { ...opts },
      clip: it.clip,
      allowPlaylist: it.allowPlaylist,
      status: "queued",
      progress: null,
      files: [],
      addedAt: Date.now(),
    });
  }
  save();
  pump();
  return items.length;
}

export function enqueueWithToast(items: NewJob[]) {
  const n = enqueue(items);
  if (n) {
    toast(n === 1 ? "Added to queue" : `Added ${n} downloads to queue`, "success", {
      label: "View",
      run: () => go("queue"),
    });
  }
}

function running() {
  return queue.jobs.filter((j) => j.status === "running").length;
}

export function pump() {
  let slots = Math.max(1, settings.concurrency) - running();
  for (const j of queue.jobs) {
    if (slots <= 0) break;
    if (j.status === "queued") {
      run(j.id);
      slots--;
    }
  }
}

function applyEvent(j: Job, e: DlEvent) {
  switch (e.type) {
    case "meta":
      if (e.title) j.title = e.title;
      if (!j.thumbnail && e.videoId?.length === 11) j.thumbnail = `https://i.ytimg.com/vi/${e.videoId}/mqdefault.jpg`;
      j.phase = undefined;
      break;
    case "progress": {
      const p = e.total ? Math.min(1, (e.downloaded ?? 0) / e.total) : null;
      // Video + audio are fetched as two streams; weight them so the bar
      // doesn't jump back to 0 when the audio stream starts.
      let overall = p;
      if (p != null && j.opts.mode === "video") {
        if (e.stream === "video") overall = p * 0.88;
        else if (e.stream === "audio") overall = 0.88 + p * 0.12;
      }
      if (overall != null && e.count && e.index) overall = (e.index - 1 + overall) / e.count;
      j.progress = overall;
      j.downloaded = e.downloaded;
      j.total = e.total;
      j.speed = e.speed;
      j.eta = e.eta;
      j.stream = e.stream;
      j.index = e.index;
      j.count = e.count;
      j.phase = undefined;
      break;
    }
    case "phase":
      j.phase = e.name;
      j.speed = null;
      j.eta = null;
      break;
    case "file":
      j.files.push(e.path);
      break;
  }
}

async function run(id: string) {
  const j = queue.jobs.find((x) => x.id === id);
  if (!j) return;
  j.status = "running";
  j.error = undefined;
  j.files = [];
  j.progress = j.clip ? null : 0;
  j.phase = j.clip ? "Cutting section" : "Starting";
  try {
    const files = await api.startDownload(
      {
        id: j.id,
        url: j.url,
        mode: j.opts.mode,
        quality: j.opts.quality,
        videoFormat: j.opts.videoFormat,
        audioFormat: j.opts.audioFormat,
        audioQuality: j.opts.audioQuality,
        clip: j.clip ?? null,
        outputDir: settings.outputDir,
        filenameTemplate: settings.filenameTemplate,
        embedMetadata: settings.embedMetadata,
        embedThumbnail: settings.embedThumbnail,
        embedSubs: settings.embedSubs,
        sponsorblock: settings.sponsorblock,
        rateLimit: settings.rateLimit || null,
        cookies: settings.cookies || null,
        ytdlpPath: settings.ytdlpPath || null,
        allowPlaylist: !!j.allowPlaylist,
      },
      (e) => {
        const live = queue.jobs.find((x) => x.id === id);
        if (live) applyEvent(live, e);
      },
    );
    const done = queue.jobs.find((x) => x.id === id);
    if (done) {
      done.status = "done";
      done.files = files.length ? files : done.files;
      done.progress = 1;
      done.phase = undefined;
      done.finishedAt = Date.now();
      notifyDone(done);
    }
  } catch (err) {
    const f = queue.jobs.find((x) => x.id === id);
    if (f) {
      const msg = String(err);
      f.status = msg === "Cancelled" ? "cancelled" : "error";
      f.error = msg === "Cancelled" ? undefined : msg;
      f.phase = undefined;
      f.finishedAt = Date.now();
      if (f.status === "error") toast(`Failed: ${f.title}`, "error");
    }
  } finally {
    save();
    pump();
  }
}

async function notifyDone(j: Job) {
  const file = j.files[j.files.length - 1];
  toast(`Downloaded “${j.title}”`, "success", file ? { label: "Show", run: () => api.revealPath(file) } : undefined);
  try {
    const w = getCurrentWindow();
    if (!(await w.isFocused())) await w.requestUserAttention(UserAttentionType.Informational);
  } catch {}
}

export async function cancelJob(id: string) {
  const j = queue.jobs.find((x) => x.id === id);
  if (!j) return;
  if (j.status === "queued") {
    j.status = "cancelled";
    save();
  } else if (j.status === "running") {
    j.phase = "Cancelling";
    await api.cancel(id);
  }
}

export function retryJob(id: string) {
  const j = queue.jobs.find((x) => x.id === id);
  if (!j) return;
  j.status = "queued";
  j.error = undefined;
  j.progress = null;
  j.files = [];
  save();
  pump();
}

export function removeJob(id: string) {
  const i = queue.jobs.findIndex((x) => x.id === id);
  if (i >= 0 && queue.jobs[i].status !== "running") {
    queue.jobs.splice(i, 1);
    save();
  }
}

export function clearFinished() {
  queue.jobs = queue.jobs.filter((j) => j.status === "running" || j.status === "queued");
  save();
}

export function cancelAll() {
  for (const j of queue.jobs) if (j.status === "queued" || j.status === "running") cancelJob(j.id);
}

export function fileLabel(j: Job): string {
  const f = j.files[j.files.length - 1];
  return f ? basename(f) : "";
}

// ---------- Taskbar progress ----------

$effect.root(() => {
  let last = "";
  $effect(() => {
    const active = queue.jobs.filter((j) => j.status === "running" || j.status === "queued");
    let state: { status: ProgressBarStatus; progress?: number };
    if (!active.length) state = { status: ProgressBarStatus.None };
    else {
      const known = active.filter((j) => j.progress != null);
      if (!known.length) state = { status: ProgressBarStatus.Indeterminate };
      else {
        const avg = active.reduce((a, j) => a + (j.progress ?? 0), 0) / active.length;
        state = { status: ProgressBarStatus.Normal, progress: Math.round(avg * 100) };
      }
    }
    const sig = JSON.stringify(state);
    if (sig === last) return;
    last = sig;
    getCurrentWindow()
      .setProgressBar(state)
      .catch(() => {});
  });
});
