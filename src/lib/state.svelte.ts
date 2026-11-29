import { api, type ToolStatus } from "./api";
import { uid } from "./util";

// ---------- Settings (persisted) ----------

export type Mode = "video" | "audio";

export type Settings = {
  outputDir: string;
  filenameTemplate: string;
  concurrency: number;
  rateLimit: string;
  mode: Mode;
  quality: string;
  videoFormat: "mp4" | "mkv";
  audioFormat: "mp3" | "m4a" | "opus" | "flac" | "wav";
  audioQuality: string;
  embedMetadata: boolean;
  embedThumbnail: boolean;
  embedSubs: boolean;
  sponsorblock: boolean;
  preciseCuts: boolean;
  cookies: string;
  ytdlpPath: string;
  theme: "system" | "dark" | "light";
  extAutoStart: boolean;
  autoCheckUpdates: boolean;
  lastUpdateCheck: number;
  /** The first-run setup screen was finished or skipped. */
  setupDone: boolean;
};

const DEFAULTS: Settings = {
  outputDir: "",
  filenameTemplate: "%(title)s.%(ext)s",
  concurrency: 3,
  rateLimit: "",
  mode: "video",
  quality: "best",
  videoFormat: "mp4",
  audioFormat: "mp3",
  audioQuality: "0",
  embedMetadata: true,
  embedThumbnail: true,
  embedSubs: false,
  sponsorblock: false,
  preciseCuts: true,
  cookies: "",
  ytdlpPath: "",
  theme: "system",
  extAutoStart: false,
  autoCheckUpdates: true,
  lastUpdateCheck: 0,
  setupDone: false,
};

const SETTINGS_KEY = "tubegrab.settings.v1";

function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) return { ...DEFAULTS, ...JSON.parse(raw) };
  } catch {}
  return { ...DEFAULTS };
}

export const settings = $state<Settings>(loadSettings());

$effect.root(() => {
  $effect(() => {
    const snapshot = JSON.stringify(settings);
    try {
      localStorage.setItem(SETTINGS_KEY, snapshot);
    } catch {}
  });
  $effect(() => {
    const t = settings.theme;
    if (t === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = t;
  });
});

export async function initSettings() {
  if (!settings.outputDir) {
    try {
      settings.outputDir = await api.defaultDownloadDir();
    } catch {}
  }
}

export function resetSettings() {
  const keep = { outputDir: settings.outputDir, lastUpdateCheck: settings.lastUpdateCheck, setupDone: settings.setupDone };
  Object.assign(settings, DEFAULTS, keep);
}

// ---------- Navigation ----------

export type View = "home" | "browse" | "queue" | "settings";

export const nav = $state({
  view: "home" as View,
  /** Set to hand a URL to a view; the view consumes and clears it. */
  homeUrl: null as string | null,
  batchText: null as string | null,
  browseUrl: null as string | null,
});

export function go(view: View) {
  nav.view = view;
}

export function openInHome(url: string) {
  nav.homeUrl = url;
  nav.view = "home";
}

export function openInBrowse(url: string) {
  nav.browseUrl = url;
  nav.view = "browse";
}

// ---------- Toasts ----------

export type Toast = {
  id: string;
  message: string;
  kind: "info" | "success" | "error";
  action?: { label: string; run: () => void };
};

export const toasts = $state<Toast[]>([]);

export function toast(message: string, kind: Toast["kind"] = "info", action?: Toast["action"], ms = 4200) {
  const id = uid();
  toasts.push({ id, message, kind, action });
  if (toasts.length > 4) toasts.shift();
  setTimeout(() => dismissToast(id), ms);
}

export function dismissToast(id: string) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

// ---------- Tool status ----------

export const tools = $state({ checking: true, status: null as ToolStatus | null });

// ---------- First-run setup ----------

export const setup = $state({ open: false });

export function openSetup() {
  setup.open = true;
}

export function closeSetup() {
  settings.setupDone = true;
  setup.open = false;
}

export async function checkTools() {
  tools.checking = true;
  try {
    tools.status = await api.checkTools(settings.ytdlpPath);
  } catch (e) {
    tools.status = { ytdlp: null, ffmpeg: null, error: String(e) };
  } finally {
    tools.checking = false;
  }
}
