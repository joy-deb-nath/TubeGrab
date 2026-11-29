// ---------- URL helpers ----------

export type UrlKind = "video" | "channel" | "playlist" | "unknown";

const YT_HOST = /(^|\.)(youtube\.com|youtube-nocookie\.com|youtu\.be)$/i;

export function toUrl(raw: string): URL | null {
  let s = raw.trim();
  if (!s) return null;
  if (!/^https?:\/\//i.test(s)) {
    if (/^(www\.|m\.|music\.)?(youtube\.com|youtu\.be)\//i.test(s)) s = "https://" + s;
    else return null;
  }
  try {
    return new URL(s);
  } catch {
    return null;
  }
}

export function isUrl(raw: string): boolean {
  return toUrl(raw) !== null;
}

export function classifyUrl(raw: string): UrlKind {
  const u = toUrl(raw);
  if (!u) return "unknown";
  if (!YT_HOST.test(u.hostname)) return "unknown";
  const p = u.pathname;
  if (u.hostname.endsWith("youtu.be")) return "video";
  if (p.startsWith("/watch") && u.searchParams.get("v")) return "video";
  if (p.startsWith("/shorts/") || p.startsWith("/live/") || p.startsWith("/embed/")) return "video";
  if (p.startsWith("/playlist") && u.searchParams.get("list")) return "playlist";
  if (/^\/(@[^/]+|channel\/[^/]+|c\/[^/]+|user\/[^/]+)/.test(p)) return "channel";
  return "unknown";
}

export type ChannelTab = "videos" | "shorts" | "streams" | "playlists";

/** Returns the channel root (no tab) and the tab in the URL, if any. */
export function splitChannelUrl(raw: string): { base: string; tab: ChannelTab | null } | null {
  const u = toUrl(raw);
  if (!u) return null;
  const m = u.pathname.match(/^\/(@[^/]+|channel\/[^/]+|c\/[^/]+|user\/[^/]+)(?:\/([^/?#]+))?/);
  if (!m) return null;
  const base = `https://www.youtube.com/${m[1]}`;
  const t = (m[2] || "").toLowerCase();
  const tab = (["videos", "shorts", "streams", "playlists"] as const).find((x) => x === t) ?? null;
  return { base, tab };
}

/** Extracts all http(s) links from free text (one per line, or mixed). */
export function extractUrls(text: string): string[] {
  const found = new Set<string>();
  for (const token of text.split(/[\s,]+/)) {
    const u = toUrl(token.replace(/^[<("']+|[>)"']+$/g, ""));
    if (u) found.add(u.toString());
  }
  return [...found];
}

export function videoIdFromUrl(raw: string): string | null {
  const u = toUrl(raw);
  if (!u) return null;
  if (u.hostname.endsWith("youtu.be")) return u.pathname.slice(1, 12) || null;
  const v = u.searchParams.get("v");
  if (v) return v;
  const m = u.pathname.match(/^\/(shorts|live|embed)\/([\w-]{11})/);
  return m ? m[2] : null;
}

export function thumbFor(url: string): string | undefined {
  const id = videoIdFromUrl(url);
  return id ? `https://i.ytimg.com/vi/${id}/mqdefault.jpg` : undefined;
}

// ---------- Formatting ----------

export function fmtDuration(sec?: number | null): string {
  if (sec == null || !isFinite(sec)) return "";
  const t = Math.max(0, Math.round(sec));
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const s = t % 60;
  const ss = String(s).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/** Parses "1:02:03", "62:03", "93", "1h2m3s" into seconds. */
export function parseTime(raw: string): number | null {
  const s = raw.trim().toLowerCase();
  if (!s) return null;
  const hms = s.match(/^(?:(\d+(?:\.\d+)?)h)?\s*(?:(\d+(?:\.\d+)?)m)?\s*(?:(\d+(?:\.\d+)?)s?)?$/);
  if (hms && /[hms]/.test(s)) {
    return (+(hms[1] || 0)) * 3600 + (+(hms[2] || 0)) * 60 + (+(hms[3] || 0));
  }
  const parts = s.split(":");
  if (parts.length > 3 || parts.some((p) => !/^\d+(\.\d+)?$/.test(p))) return null;
  return parts.reduce((acc, p) => acc * 60 + parseFloat(p), 0);
}

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

export function fmtViews(n?: number | null): string {
  if (n == null) return "";
  return `${compact.format(n)} views`;
}

export function fmtDate(yyyymmdd?: string | null): string {
  if (!yyyymmdd || yyyymmdd.length !== 8) return "";
  const d = new Date(+yyyymmdd.slice(0, 4), +yyyymmdd.slice(4, 6) - 1, +yyyymmdd.slice(6, 8));
  const days = (Date.now() - d.getTime()) / 86_400_000;
  if (days < 1) return "today";
  if (days < 2) return "yesterday";
  if (days < 7) return `${Math.floor(days)} days ago`;
  if (days < 30) return `${Math.floor(days / 7)} wk ago`;
  if (days < 365) return `${Math.floor(days / 30)} mo ago`;
  const y = Math.floor(days / 365);
  return `${y} yr${y > 1 ? "s" : ""} ago`;
}

export function fmtBytes(b?: number | null): string {
  if (b == null || !isFinite(b)) return "";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (b >= 1024 && i < u.length - 1) {
    b /= 1024;
    i++;
  }
  return `${b.toFixed(b >= 100 || i === 0 ? 0 : 1)} ${u[i]}`;
}

export function fmtEta(sec?: number | null): string {
  if (sec == null || !isFinite(sec)) return "";
  if (sec < 60) return `${Math.round(sec)}s left`;
  if (sec < 3600) return `${Math.floor(sec / 60)}m ${Math.round(sec % 60)}s left`;
  return `${Math.floor(sec / 3600)}h ${Math.floor((sec % 3600) / 60)}m left`;
}

export function uid(): string {
  return Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
}

export function basename(p: string): string {
  return p.split(/[\\/]/).pop() || p;
}

export function dirname(p: string): string {
  const i = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
  return i > 0 ? p.slice(0, i) : p;
}
