import { invoke, Channel } from "@tauri-apps/api/core";

export type Quality = { height: number; fps: number | null };

export type VideoInfo = {
  kind: "video";
  id: string;
  title: string;
  url: string;
  channel: string | null;
  duration: number | null;
  viewCount: number | null;
  uploadDate: string | null;
  thumbnail: string | null;
  qualities: Quality[];
  isLive: boolean;
};

export type PlaylistInfo = { kind: "playlist"; title: string; url: string };
export type ProbeResult = VideoInfo | PlaylistInfo;

export type Entry = {
  id: string;
  url: string;
  title: string;
  duration: number | null;
  viewCount: number | null;
  uploadDate: string | null;
  thumbnail: string | null;
  liveStatus: string | null;
  isPlaylist: boolean;
};

export type ListEvent =
  | { type: "info"; title: string | null; channel: string | null }
  | { type: "entries"; items: Entry[] };

export type DlEvent =
  | { type: "meta"; videoId: string; title: string }
  | {
      type: "progress";
      downloaded: number | null;
      total: number | null;
      speed: number | null;
      eta: number | null;
      stream: "video" | "audio" | "av";
      index: number | null;
      count: number | null;
    }
  | { type: "phase"; name: string }
  | { type: "file"; path: string };

export type PkgUpdate = { name: string; from: string | null; to: string };

export type Component = {
  id: "ytdlp" | "ffmpeg" | "deno";
  name: string;
  role: string;
  installed: string | null;
  latest: string | null;
  source: "pip" | "winget" | "scoop" | "brew" | "standalone" | "manual" | "missing";
  path: string | null;
  updateAvailable: boolean;
  action: "update" | "install" | null;
  actionLabel: string | null;
  note: string | null;
  packages: PkgUpdate[];
  error: string | null;
};

/** Which OS this is and what TubeGrab can install missing tools with. */
export type SetupInfo = { os: "windows" | "macos" | "linux" | string; installer: "winget" | "brew" | null };

export type ToolStatus ={ ytdlp: string | null; ffmpeg: string | null; error: string | null };

export type DownloadRequest = {
  id: string;
  url: string;
  mode: "video" | "audio";
  quality: string;
  videoFormat: string;
  audioFormat: string;
  audioQuality: string;
  clip: { start: number; end: number; precise: boolean } | null;
  outputDir: string;
  filenameTemplate: string;
  embedMetadata: boolean;
  embedThumbnail: boolean;
  embedSubs: boolean;
  sponsorblock: boolean;
  rateLimit: string | null;
  cookies: string | null;
  ytdlpPath: string | null;
  allowPlaylist: boolean;
};

export const api = {
  checkTools: (ytdlpPath: string) => invoke<ToolStatus>("check_tools", { ytdlpPath: ytdlpPath || null }),

  probe: (url: string, ytdlpPath: string, cookies: string) =>
    invoke<ProbeResult>("probe", { url, ytdlpPath: ytdlpPath || null, cookies: cookies || null }),

  listEntries: (jobId: string, url: string, ytdlpPath: string, cookies: string, onEvent: (e: ListEvent) => void) => {
    const ch = new Channel<ListEvent>();
    ch.onmessage = onEvent;
    return invoke<number>("list_entries", {
      jobId,
      url,
      ytdlpPath: ytdlpPath || null,
      cookies: cookies || null,
      onEvent: ch,
    });
  },

  startDownload: (request: DownloadRequest, onEvent: (e: DlEvent) => void) => {
    const ch = new Channel<DlEvent>();
    ch.onmessage = onEvent;
    return invoke<string[]>("start_download", { request, onEvent: ch });
  },

  checkComponents: (ytdlpPath: string, online: boolean) =>
    invoke<Component[]>("check_components", { ytdlpPath: ytdlpPath || null, online }),

  updateComponent: (id: string, action: string, ytdlpPath: string, onLog: (line: string) => void) => {
    const ch = new Channel<string>();
    ch.onmessage = onLog;
    return invoke<string>("update_component", { id, action, ytdlpPath: ytdlpPath || null, onLog: ch });
  },

  setupInfo: () => invoke<SetupInfo>("setup_info"),
  cancel: (id: string) => invoke<void>("cancel_job", { id }),
  startupLinks: () => invoke<string[]>("startup_links"),
  defaultDownloadDir: () => invoke<string>("default_download_dir"),
  pickFolder: (start?: string) => invoke<string | null>("pick_folder", { start: start || null }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
};
