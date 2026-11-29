//! Thin, typed wrapper around the yt-dlp CLI.
//!
//! The frontend never passes raw arguments: it sends a typed request and the
//! argument list is built here, which keeps the process boundary safe.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

use crate::proc::{command, ffmpeg_bin, spawn_error, winget_ffmpeg_dir};
#[cfg(windows)]
use crate::proc::CREATE_NO_WINDOW;

/// Tracks running child processes so they can be cancelled.
#[derive(Default)]
pub struct Procs {
    pids: Mutex<HashMap<String, u32>>,
    cancelled: Mutex<HashSet<String>>,
}

impl Procs {
    fn add(&self, id: &str, pid: Option<u32>) {
        if let Some(pid) = pid {
            self.pids.lock().unwrap().insert(id.to_string(), pid);
        }
    }
    fn remove(&self, id: &str) -> bool {
        self.pids.lock().unwrap().remove(id);
        self.cancelled.lock().unwrap().remove(id)
    }
    pub fn cancel(&self, id: &str) {
        let pid = self.pids.lock().unwrap().get(id).copied();
        if let Some(pid) = pid {
            self.cancelled.lock().unwrap().insert(id.to_string());
            kill_tree(pid);
        }
    }
    pub fn cancel_all(&self) {
        let pids: Vec<u32> = self.pids.lock().unwrap().values().copied().collect();
        for pid in pids {
            kill_tree(pid);
        }
    }
}

/// yt-dlp spawns ffmpeg children, so the whole process tree must go.
fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        // Children are spawned as process-group leaders (see proc::command),
        // so the negative PID signals yt-dlp and every FFmpeg it started.
        let _ = std::process::Command::new("kill")
            .args(["-TERM", "--", &format!("-{pid}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn ytdlp_bin(path: &Option<String>) -> String {
    match path {
        Some(p) if !p.trim().is_empty() => p.trim().to_string(),
        _ => "yt-dlp".to_string(),
    }
}

/// Pull the most useful line out of yt-dlp's stderr.
fn extract_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if let Some(err) = lines.iter().rev().find(|l| l.starts_with("ERROR:")) {
        let msg = err.trim_start_matches("ERROR:").trim();
        // Strip the "[youtube] abc123: " prefix for readability.
        let msg = match (msg.starts_with('['), msg.find("]: ")) {
            (true, Some(i)) => msg[i + 3..].to_string(),
            _ => match (msg.starts_with('['), msg.find(": ")) {
                (true, Some(i)) => msg[i + 2..].to_string(),
                _ => msg.to_string(),
            },
        };
        return msg;
    }
    lines.last().map(|s| s.to_string()).unwrap_or_else(|| "yt-dlp exited with an error".into())
}

fn is_single_video_url(url: &str) -> bool {
    url.contains("watch?") && url.contains("v=") || url.contains("youtu.be/") || url.contains("/shorts/")
}

fn cookie_args(args: &mut Vec<String>, cookies: &Option<String>) {
    if let Some(b) = cookies {
        let b = b.trim();
        if !b.is_empty() && b != "none" {
            args.push("--cookies-from-browser".into());
            args.push(b.into());
        }
    }
}

fn yt_thumb(id: &str, fallback: Option<&str>) -> Option<String> {
    if id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
    } else {
        fallback.map(str::to_string)
    }
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}
fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

// ---------------------------------------------------------------------------
// Tool check
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    ytdlp: Option<String>,
    ffmpeg: Option<String>,
    error: Option<String>,
}

async fn first_line(bin: &str, arg: &str) -> Result<String, String> {
    let out = command(bin)
        .arg(arg)
        .output()
        .await
        .map_err(|e| spawn_error(bin, e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

#[tauri::command]
pub async fn check_tools(ytdlp_path: Option<String>) -> ToolStatus {
    let bin = ytdlp_bin(&ytdlp_path);
    let ff_bin = ffmpeg_bin();
    let (y, ff) = tokio::join!(first_line(&bin, "--version"), first_line(&ff_bin, "-version"));
    let ffmpeg = ff.ok().filter(|l| !l.is_empty()).map(|l| {
        l.strip_prefix("ffmpeg version ")
            .and_then(|r| r.split_whitespace().next())
            .unwrap_or(&l)
            .to_string()
    });
    match y {
        Ok(v) => ToolStatus { ytdlp: Some(v), ffmpeg, error: None },
        Err(e) => ToolStatus { ytdlp: None, ffmpeg, error: Some(e) },
    }
}

// ---------------------------------------------------------------------------
// Probe (single URL metadata)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    height: u32,
    fps: Option<f64>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProbeResult {
    #[serde(rename_all = "camelCase")]
    Video {
        id: String,
        title: String,
        url: String,
        channel: Option<String>,
        duration: Option<f64>,
        view_count: Option<f64>,
        upload_date: Option<String>,
        thumbnail: Option<String>,
        qualities: Vec<Quality>,
        is_live: bool,
    },
    #[serde(rename_all = "camelCase")]
    Playlist { title: String, url: String },
}

#[tauri::command]
pub async fn probe(url: String, ytdlp_path: Option<String>, cookies: Option<String>) -> Result<ProbeResult, String> {
    let bin = ytdlp_bin(&ytdlp_path);
    let mut args: Vec<String> = vec!["-J".into(), "--flat-playlist".into(), "--no-warnings".into()];
    if is_single_video_url(&url) {
        args.push("--no-playlist".into());
    }
    cookie_args(&mut args, &cookies);
    args.push("--".into());
    args.push(url.clone());

    let out = command(&bin)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| spawn_error(&bin, e))?;
    if !out.status.success() {
        return Err(extract_error(&String::from_utf8_lossy(&out.stderr)));
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Couldn't read yt-dlp output: {e}"))?;

    let kind = s(&v, "_type").unwrap_or_else(|| "video".into());
    if kind == "playlist" {
        return Ok(ProbeResult::Playlist {
            title: s(&v, "title").unwrap_or_else(|| "Playlist".into()),
            url: s(&v, "webpage_url").unwrap_or(url),
        });
    }

    let id = s(&v, "id").unwrap_or_default();
    let mut by_height: Vec<Quality> = Vec::new();
    if let Some(formats) = v.get("formats").and_then(Value::as_array) {
        for fm in formats {
            let vcodec = fm.get("vcodec").and_then(Value::as_str).unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            let Some(h) = fm.get("height").and_then(Value::as_u64) else { continue };
            let fps = f(fm, "fps");
            match by_height.iter_mut().find(|q| q.height == h as u32) {
                Some(q) => {
                    if fps.unwrap_or(0.0) > q.fps.unwrap_or(0.0) {
                        q.fps = fps;
                    }
                }
                None => by_height.push(Quality { height: h as u32, fps }),
            }
        }
    }
    by_height.sort_by(|a, b| b.height.cmp(&a.height));

    Ok(ProbeResult::Video {
        thumbnail: yt_thumb(&id, s(&v, "thumbnail").as_deref())
            .map(|t| t.replace("mqdefault", "hqdefault")),
        id,
        title: s(&v, "title").unwrap_or_else(|| "Untitled".into()),
        url: s(&v, "webpage_url").unwrap_or(url),
        channel: s(&v, "channel").or_else(|| s(&v, "uploader")),
        duration: f(&v, "duration"),
        view_count: f(&v, "view_count"),
        upload_date: s(&v, "upload_date"),
        qualities: by_height,
        is_live: v.get("is_live").and_then(Value::as_bool).unwrap_or(false),
    })
}

// ---------------------------------------------------------------------------
// Channel / playlist listing (streamed)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    id: String,
    url: String,
    title: String,
    duration: Option<f64>,
    view_count: Option<f64>,
    upload_date: Option<String>,
    thumbnail: Option<String>,
    live_status: Option<String>,
    is_playlist: bool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ListEvent {
    #[serde(rename_all = "camelCase")]
    Info { title: Option<String>, channel: Option<String> },
    Entries { items: Vec<Entry> },
}

fn parse_entry(v: &Value) -> Option<Entry> {
    let id = s(v, "id")?;
    let url = s(v, "url").or_else(|| s(v, "webpage_url"))?;
    let ie = s(v, "ie_key").unwrap_or_default();
    let is_playlist = ie == "YoutubeTab" || (url.contains("list=") && !url.contains("v="));
    let fallback = v
        .get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|a| a.last())
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str);
    Some(Entry {
        thumbnail: if is_playlist { fallback.map(str::to_string) } else { yt_thumb(&id, fallback) },
        title: s(v, "title").unwrap_or_else(|| id.clone()),
        id,
        url,
        duration: f(v, "duration"),
        view_count: f(v, "view_count"),
        upload_date: s(v, "upload_date"),
        live_status: s(v, "live_status"),
        is_playlist,
    })
}

#[tauri::command]
pub async fn list_entries(
    procs: tauri::State<'_, Procs>,
    job_id: String,
    url: String,
    ytdlp_path: Option<String>,
    cookies: Option<String>,
    on_event: Channel<ListEvent>,
) -> Result<usize, String> {
    let bin = ytdlp_bin(&ytdlp_path);
    let mut args: Vec<String> = vec![
        "--flat-playlist".into(),
        "-j".into(),
        "--lazy-playlist".into(),
        "--no-warnings".into(),
        "--extractor-args".into(),
        "youtubetab:approximate_date".into(),
    ];
    cookie_args(&mut args, &cookies);
    args.push("--".into());
    args.push(url);

    let mut child = command(&bin)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(&bin, e))?;
    procs.add(&job_id, child.id());

    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let err_task = tokio::spawn(async move {
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf).await;
        buf
    });

    let mut lines = BufReader::new(stdout).lines();
    let mut batch: Vec<Entry> = Vec::new();
    let mut total = 0usize;
    let mut sent_info = false;
    let mut last_flush = Instant::now();

    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if !sent_info {
            sent_info = true;
            let _ = on_event.send(ListEvent::Info {
                title: s(&v, "playlist_title").or_else(|| s(&v, "playlist")),
                channel: s(&v, "playlist_channel").or_else(|| s(&v, "playlist_uploader")),
            });
        }
        if let Some(e) = parse_entry(&v) {
            batch.push(e);
            total += 1;
        }
        // Stream in small batches so the list fills progressively without
        // flooding the IPC bridge.
        if !batch.is_empty() && (last_flush.elapsed() > Duration::from_millis(120) || batch.len() >= 200) {
            let _ = on_event.send(ListEvent::Entries { items: std::mem::take(&mut batch) });
            last_flush = Instant::now();
        }
    }
    if !batch.is_empty() {
        let _ = on_event.send(ListEvent::Entries { items: batch });
    }

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let stderr = err_task.await.unwrap_or_default();
    let cancelled = procs.remove(&job_id);
    if cancelled {
        return Ok(total);
    }
    if !status.success() && total == 0 {
        return Err(extract_error(&stderr));
    }
    Ok(total)
}

// ---------------------------------------------------------------------------
// Downloads
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    start: f64,
    end: f64,
    precise: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    id: String,
    url: String,
    /// "video" | "audio"
    mode: String,
    /// "best" or a max height like "1080"
    quality: String,
    /// "mp4" | "mkv"
    video_format: String,
    /// "mp3" | "m4a" | "opus" | "flac" | "wav"
    audio_format: String,
    /// "0" (best VBR) or a bitrate like "192K"
    audio_quality: String,
    clip: Option<Clip>,
    output_dir: String,
    filename_template: String,
    embed_metadata: bool,
    embed_thumbnail: bool,
    embed_subs: bool,
    sponsorblock: bool,
    rate_limit: Option<String>,
    cookies: Option<String>,
    ytdlp_path: Option<String>,
    /// True when the URL is a playlist/channel that should be fully downloaded.
    #[serde(default)]
    allow_playlist: bool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DlEvent {
    #[serde(rename_all = "camelCase")]
    Meta { video_id: String, title: String },
    #[serde(rename_all = "camelCase")]
    Progress {
        downloaded: Option<f64>,
        total: Option<f64>,
        speed: Option<f64>,
        eta: Option<f64>,
        /// "video" | "audio" | "av" — which stream is currently downloading.
        stream: String,
        index: Option<u32>,
        count: Option<u32>,
    },
    Phase { name: String },
    File { path: String },
}

fn fmt_hms(secs: f64) -> String {
    let t = secs.max(0.0).round() as u64;
    let (h, m, s) = (t / 3600, (t % 3600) / 60, t % 60);
    if h > 0 {
        format!("{h}h{m:02}m{s:02}s")
    } else {
        format!("{m}m{s:02}s")
    }
}

fn build_args(r: &DownloadRequest) -> Vec<String> {
    let mut a: Vec<String> = Vec::with_capacity(48);
    let mut push = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));

    push(&["--newline", "--progress", "--no-simulate", "--no-warnings", "--no-mtime", "--color", "never"]);
    push(&[
        "--progress-template",
        "download:__P__%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.vcodec)s|%(info.acodec)s|%(info.playlist_index)s|%(info.n_entries)s",
        "--progress-template",
        "postprocess:__PP__%(progress.status)s|%(progress.postprocessor)s",
        "--print",
        "before_dl:__T__%(id)s|%(title)s",
        "--print",
        "after_move:__F__%(filepath)s",
    ]);

    let audio = r.mode == "audio";
    if audio {
        let fmt = match r.audio_format.as_str() {
            "m4a" => "ba[ext=m4a]/ba/b",
            "opus" => "ba[acodec^=opus]/ba/b",
            _ => "ba/b",
        };
        push(&["-f", fmt, "-x", "--audio-format", &r.audio_format]);
        if matches!(r.audio_format.as_str(), "mp3" | "m4a" | "opus") {
            push(&["--audio-quality", &r.audio_quality]);
        }
    } else {
        let res = if r.quality == "best" { "res".to_string() } else { format!("res:{}", r.quality) };
        let sort = if r.video_format == "mp4" {
            // Prefer H.264/AAC for maximum compatibility, without sacrificing resolution.
            format!("{res},fps,vcodec:h264,acodec:aac")
        } else {
            format!("{res},fps")
        };
        push(&["-f", "bv*+ba/b", "-S", &sort, "--merge-output-format", &r.video_format]);
        // Chapters and subtitles describe the whole video; embedding them in a
        // clip adds tracks that run past the cut, so players report the wrong length.
        if r.clip.is_none() {
            push(&["--embed-chapters"]);
            if r.embed_subs {
                push(&["--embed-subs", "--sub-langs", "en.*,-live_chat"]);
            }
        }
    }
    if r.clip.is_some() {
        // --embed-metadata would otherwise still embed the full chapter list.
        push(&["--no-embed-chapters"]);
    }

    if r.embed_metadata {
        push(&["--embed-metadata"]);
    }
    let thumb_ok = if audio { matches!(r.audio_format.as_str(), "mp3" | "m4a" | "flac") } else { true };
    if r.embed_thumbnail && thumb_ok {
        push(&["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
    }
    if r.sponsorblock && r.clip.is_none() {
        push(&["--sponsorblock-remove", "sponsor,selfpromo,interaction"]);
    }
    if let Some(rate) = r.rate_limit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        push(&["--limit-rate", rate]);
    }

    let mut template = if r.filename_template.trim().is_empty() {
        "%(title)s.%(ext)s".to_string()
    } else {
        r.filename_template.trim().to_string()
    };

    if let Some(c) = &r.clip {
        let section = format!("*{:.3}-{:.3}", c.start, c.end);
        push(&["--download-sections", &section]);
        if c.precise {
            push(&["--force-keyframes-at-cuts"]);
        }
        let label = format!(" [{}-{}]", fmt_hms(c.start), fmt_hms(c.end));
        template = match template.rfind(".%(ext)s") {
            Some(i) => format!("{}{}{}", &template[..i], label, &template[i..]),
            None => format!("{template}{label}"),
        };
    }

    if !r.output_dir.trim().is_empty() {
        push(&["-P", r.output_dir.trim()]);
    }
    push(&["-o", &template]);

    if !r.allow_playlist {
        push(&["--no-playlist"]);
    }
    drop(push);
    cookie_args(&mut a, &r.cookies);
    a.push("--".into());
    a.push(r.url.clone());
    a
}

fn num(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[tauri::command]
pub async fn start_download(
    procs: tauri::State<'_, Procs>,
    request: DownloadRequest,
    on_event: Channel<DlEvent>,
) -> Result<Vec<String>, String> {
    let bin = ytdlp_bin(&request.ytdlp_path);
    let mut args = build_args(&request);
    if let Some(dir) = winget_ffmpeg_dir() {
        // Use the updatable winget FFmpeg over whatever is first on PATH.
        let at = args.len() - 2;
        args.insert(at, dir.to_string_lossy().into_owned());
        args.insert(at, "--ffmpeg-location".into());
    }
    let id = request.id.clone();

    let mut child = command(&bin)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(&bin, e))?;
    procs.add(&id, child.id());

    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf).await;
        String::from_utf8_lossy(&buf).into_owned()
    });

    let mut reader = BufReader::new(stdout);
    let mut raw = Vec::new();
    let mut files: Vec<String> = Vec::new();
    let mut last_progress = Instant::now() - Duration::from_secs(1);

    loop {
        raw.clear();
        match reader.read_until(b'\n', &mut raw).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&raw);
        let line = line.trim_end_matches(['\r', '\n']);

        if let Some(rest) = line.strip_prefix("__P__") {
            // Throttle to ~6 updates/sec; the UI doesn't need more.
            if last_progress.elapsed() < Duration::from_millis(160) {
                continue;
            }
            last_progress = Instant::now();
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() < 9 {
                continue;
            }
            let (vc, ac) = (p[5], p[6]);
            let stream = match (vc != "none" && vc != "NA", ac != "none" && ac != "NA") {
                (true, true) => "av",
                (true, false) => "video",
                (false, true) => "audio",
                _ => "av",
            };
            let _ = on_event.send(DlEvent::Progress {
                downloaded: num(p[0]),
                total: num(p[1]).or_else(|| num(p[2])),
                speed: num(p[3]),
                eta: num(p[4]),
                stream: stream.into(),
                index: p[7].parse().ok(),
                count: p[8].parse().ok(),
            });
        } else if let Some(rest) = line.strip_prefix("__PP__") {
            let mut it = rest.splitn(2, '|');
            let status = it.next().unwrap_or("");
            let name = it.next().unwrap_or("");
            if status == "started" && name != "MoveFiles" {
                let label = match name {
                    "Merger" => "Merging",
                    "FFmpegExtractAudio" => "Converting audio",
                    "FFmpegVideoRemuxer" | "FFmpegVideoConvertor" => "Converting",
                    "EmbedThumbnail" => "Embedding thumbnail",
                    "FFmpegMetadata" => "Writing metadata",
                    "FFmpegEmbedSubtitle" => "Embedding subtitles",
                    "SponsorBlock" | "ModifyChapters" => "Removing sponsors",
                    "FFmpegThumbnailsConvertor" => "Processing thumbnail",
                    _ => "Processing",
                };
                let _ = on_event.send(DlEvent::Phase { name: label.into() });
            }
        } else if let Some(rest) = line.strip_prefix("__T__") {
            let mut it = rest.splitn(2, '|');
            let video_id = it.next().unwrap_or("").to_string();
            let title = it.next().unwrap_or("").to_string();
            let _ = on_event.send(DlEvent::Meta { video_id, title });
            last_progress = Instant::now() - Duration::from_secs(1);
        } else if let Some(rest) = line.strip_prefix("__F__") {
            files.push(rest.to_string());
            let _ = on_event.send(DlEvent::File { path: rest.to_string() });
        }
    }

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let stderr = err_task.await.unwrap_or_default();
    if procs.remove(&id) {
        return Err("Cancelled".into());
    }
    if !status.success() {
        // Partial success in a playlist still counts if we got files.
        if files.is_empty() {
            return Err(extract_error(&stderr));
        }
    }
    Ok(files)
}

#[tauri::command]
pub fn cancel_job(procs: tauri::State<'_, Procs>, id: String) {
    procs.cancel(&id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_extraction() {
        let e = "WARNING: x\nERROR: [youtube] abc: Video unavailable\n";
        assert_eq!(extract_error(e), "Video unavailable");
    }

    #[test]
    fn hms() {
        assert_eq!(fmt_hms(65.0), "1m05s");
        assert_eq!(fmt_hms(3723.0), "1h02m03s");
    }

    #[test]
    fn clip_label_inserted_before_ext() {
        let r = DownloadRequest {
            id: "1".into(),
            url: "https://youtu.be/x".into(),
            mode: "video".into(),
            quality: "1080".into(),
            video_format: "mp4".into(),
            audio_format: "mp3".into(),
            audio_quality: "0".into(),
            clip: Some(Clip { start: 3.0, end: 9.5, precise: true }),
            output_dir: "C:\\out".into(),
            filename_template: "%(title)s.%(ext)s".into(),
            embed_metadata: true,
            embed_thumbnail: true,
            embed_subs: true,
            sponsorblock: true,
            rate_limit: None,
            cookies: None,
            ytdlp_path: None,
            allow_playlist: false,
        };
        let a = build_args(&r);
        let i = a.iter().position(|x| x == "-o").unwrap();
        assert_eq!(a[i + 1], "%(title)s [0m03s-0m10s].%(ext)s");
        assert!(a.contains(&"*3.000-9.500".to_string()));
        assert!(!a.contains(&"--sponsorblock-remove".to_string()));
        // Full-video chapters/subtitles must not leak into a clip.
        assert!(!a.contains(&"--embed-chapters".to_string()));
        assert!(!a.contains(&"--embed-subs".to_string()));
        assert!(a.contains(&"--no-embed-chapters".to_string()));
        assert_eq!(a[a.len() - 2], "--");

        // A full download keeps chapters and subtitles.
        let full = DownloadRequest { clip: None, ..r };
        let a = build_args(&full);
        assert!(a.contains(&"--embed-chapters".to_string()));
        assert!(a.contains(&"--embed-subs".to_string()));
        assert!(!a.contains(&"--no-embed-chapters".to_string()));
    }
}
