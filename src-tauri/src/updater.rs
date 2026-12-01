//! Detects how yt-dlp, FFmpeg and Deno are installed and updates them with
//! the matching package manager (pip, winget, scoop, Homebrew, or self-update).
//!
//! Missing tools are installed with winget on Windows and Homebrew on macOS.

use crate::proc::{command, real_path, spawn_error, which, winget_ffmpeg_dir};
use crate::ytdlp::ytdlp_bin;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::io::AsyncReadExt;

const WINGET_NO_UPGRADE: i32 = 0x8A15_002Bu32 as i32;
const WINGET_ALREADY_INSTALLED: i32 = 0x8A15_0061u32 as i32;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PkgUpdate {
    name: String,
    from: Option<String>,
    to: String,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    id: String,
    name: String,
    role: String,
    installed: Option<String>,
    latest: Option<String>,
    /// pip | winget | scoop | brew | standalone | manual | missing
    source: String,
    path: Option<String>,
    update_available: bool,
    /// "update" | "install"
    action: Option<String>,
    action_label: Option<String>,
    note: Option<String>,
    packages: Vec<PkgUpdate>,
    error: Option<String>,
}

#[derive(Clone, Debug)]
enum Source {
    Pip { python: String, user: bool },
    Winget(String),
    Scoop(String),
    Brew(String),
    Standalone,
    Manual,
    Missing,
}

impl Source {
    fn label(&self) -> &'static str {
        match self {
            Source::Pip { .. } => "pip",
            Source::Winget(_) => "winget",
            Source::Scoop(_) => "scoop",
            Source::Brew(_) => "brew",
            Source::Standalone => "standalone",
            Source::Manual => "manual",
            Source::Missing => "missing",
        }
    }
    fn updatable(&self) -> bool {
        !matches!(self, Source::Manual | Source::Missing)
    }
}

// ---------------------------------------------------------------------------
// Installer (what installs missing tools on this OS)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Installer {
    Winget,
    Brew,
}

/// winget ships with Windows 10 (1809+) and 11. On macOS, Homebrew has to be installed by the user.
fn installer() -> Option<Installer> {
    if cfg!(windows) {
        Some(Installer::Winget)
    } else if cfg!(target_os = "macos") {
        which("brew").map(|_| Installer::Brew)
    } else {
        None
    }
}

fn winget_package(id: &str) -> &'static str {
    match id {
        "ytdlp" => "yt-dlp.yt-dlp",
        "ffmpeg" => "Gyan.FFmpeg",
        _ => "DenoLand.Deno",
    }
}

fn brew_formula_for(id: &str) -> &'static str {
    match id {
        "ytdlp" => "yt-dlp",
        "ffmpeg" => "ffmpeg",
        _ => "deno",
    }
}

/// What to tell the user when TubeGrab can't install a tool itself.
fn manual_hint(id: &str) -> String {
    let formula = brew_formula_for(id);
    if cfg!(target_os = "macos") {
        format!("Install Homebrew from brew.sh, then click Re-check. Or run `brew install {formula}` in Terminal.")
    } else {
        format!("Install {formula} with your system's package manager, then click Re-check.")
    }
}

/// "Required. Installs with winget (no admin needed)." and friends.
fn install_note(prefix: &str, id: &str) -> String {
    let how = match installer() {
        Some(Installer::Winget) => "Installs with winget (no admin needed).".to_string(),
        Some(Installer::Brew) => "Installs with Homebrew.".to_string(),
        None => manual_hint(id),
    };
    format!("{prefix} {how}")
}

/// Offers the Install button only where TubeGrab can actually install.
fn offer_install(c: &mut Component, prefix: &str) {
    if installer().is_some() {
        c.action = Some("install".into());
        c.action_label = Some("Install".into());
    }
    c.note = Some(install_note(prefix, &c.id));
}

fn install_command(id: &str) -> Result<(String, Vec<String>), String> {
    match installer() {
        Some(Installer::Winget) => Ok(("winget".into(), winget_args("install", winget_package(id)))),
        Some(Installer::Brew) => Ok(("brew".into(), vec!["install".into(), brew_formula_for(id).into()])),
        None => Err(manual_hint(id)),
    }
}

/// Which installer this OS uses, for the first-run setup screen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupInfo {
    /// windows | macos | linux
    os: &'static str,
    /// winget | brew, or None when TubeGrab can't install tools itself.
    installer: Option<&'static str>,
}

#[tauri::command]
pub fn setup_info() -> SetupInfo {
    SetupInfo {
        os: std::env::consts::OS,
        installer: installer().map(|i| match i {
            Installer::Winget => "winget",
            Installer::Brew => "brew",
        }),
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

struct Output {
    stdout: String,
    stderr: String,
    ok: bool,
}

async fn run(bin: &str, args: &[&str]) -> Result<Output, String> {
    let out = command(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| spawn_error(bin, e))?;
    Ok(Output {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        ok: out.status.success(),
    })
}

async fn fetch(url: &str) -> Option<String> {
    let out = run("curl", &["-fsSL", "--max-time", "12", "-A", "TubeGrab", url]).await.ok()?;
    out.ok.then(|| out.stdout.trim().to_string()).filter(|s| !s.is_empty())
}

async fn github_latest(repo: &str) -> Option<String> {
    let body = fetch(&format!("https://api.github.com/repos/{repo}/releases/latest")).await?;
    let v: Value = serde_json::from_str(&body).ok()?;
    v.get("tag_name")?.as_str().map(|t| t.trim_start_matches('v').to_string())
}

async fn winget_latest(id: &str) -> Option<String> {
    let out = run(
        "winget",
        &["show", "--id", id, "-e", "--disable-interactivity", "--accept-source-agreements"],
    )
    .await
    .ok()?;
    out.stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("Version:").map(|v| v.trim().to_string()))
}

/// The version Homebrew would install now (`brew upgrade` refreshes its index first).
async fn brew_latest(formula: &str) -> Option<String> {
    let body = fetch(&format!("https://formulae.brew.sh/api/formula/{formula}.json")).await?;
    let v: Value = serde_json::from_str(&body).ok()?;
    v.get("versions")?.get("stable")?.as_str().map(str::to_string)
}

/// Numeric, segment-wise comparison: "2026.12.01" > "2026.11.23", "9.1" > "8.0".
fn is_newer(latest: &str, installed: &str) -> bool {
    let nums = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
    };
    let (a, b) = (nums(latest), nums(installed));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a > b
}

fn winget_id(real: &Path) -> Option<String> {
    real.components().find_map(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.find("_Microsoft.Winget").map(|i| s[..i].to_string())
    })
}

fn scoop_app(real: &Path) -> Option<String> {
    let parts: Vec<String> = real.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let i = parts.iter().position(|p| p == "scoop")?;
    (parts.get(i + 1)? == "apps").then(|| parts.get(i + 2).cloned()).flatten()
}

/// Homebrew keeps everything under `<prefix>/Cellar/<formula>/<version>/`.
fn brew_formula(real: &Path) -> Option<String> {
    let parts: Vec<String> = real.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let i = parts.iter().position(|p| p == "Cellar")?;
    parts.get(i + 2).and(parts.get(i + 1)).cloned()
}

fn source_from_path(real: &Path) -> Source {
    if let Some(formula) = brew_formula(real) {
        return Source::Brew(formula);
    }
    if let Some(id) = winget_id(real) {
        return Source::Winget(id);
    }
    if let Some(app) = scoop_app(real) {
        return Source::Scoop(app);
    }
    Source::Manual
}

/// pip console-script launchers end with `#!"C:\path\python.exe"` + a zip.
#[cfg(windows)]
fn launcher_python(exe: &Path) -> Option<String> {
    let data = std::fs::read(exe).ok()?;
    let tail = &data[data.len().saturating_sub(64 * 1024)..];
    let i = tail.windows(2).rposition(|w| w == b"#!")?;
    let line = tail[i + 2..].split(|&b| b == b'\n').next()?;
    let line = String::from_utf8_lossy(line).trim().trim_matches('"').to_string();
    (line.to_ascii_lowercase().ends_with(".exe") && Path::new(&line).exists()).then_some(line)
}

/// On macOS and Linux, pip console scripts are text files starting with `#!/path/to/python`.
#[cfg(not(windows))]
fn launcher_python(script: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = [0u8; 512];
    let n = std::fs::File::open(script).ok()?.read(&mut head).ok()?;
    let first = head[..n].split(|&b| b == b'\n').next()?;
    let line = String::from_utf8_lossy(first.strip_prefix(b"#!")?).trim().to_string();
    shebang_python(&line)
}

/// `/usr/bin/env python3` -> `python3`; `/x/venv/bin/python` -> itself if it exists.
#[cfg(any(not(windows), test))]
fn shebang_python(line: &str) -> Option<String> {
    let prog = match line.strip_prefix("/usr/bin/env ") {
        Some(rest) => rest.split_whitespace().next()?.to_string(),
        None => line.split_whitespace().next()?.to_string(),
    };
    let name = Path::new(&prog).file_name()?.to_string_lossy().to_lowercase();
    if !name.starts_with("python") {
        return None;
    }
    (!prog.contains('/') || Path::new(&prog).exists()).then_some(prog)
}

async fn find_pip_python(launcher: &Path) -> Option<String> {
    if let Some(p) = launcher_python(launcher) {
        return Some(p);
    }
    let candidates: &[&str] = if cfg!(windows) { &["py", "python"] } else { &["python3", "python"] };
    for &cand in candidates {
        if let Ok(o) = run(cand, &["-m", "pip", "show", "yt-dlp"]).await {
            if o.ok {
                return Some(cand.to_string());
            }
        }
    }
    None
}

/// A `pip install --user` copy: the upgrade must use `--user` too.
fn is_user_site(path: &Path) -> bool {
    let s = path.to_string_lossy().to_lowercase().replace('\\', "/");
    s.contains("/appdata/roaming/python/") // Windows
        || s.contains("/library/python/") // macOS
        || s.contains("/.local/bin/") // Linux
}

/// pipx and other virtualenvs: `--user` isn't allowed there.
fn in_venv(python: &str) -> bool {
    let p = Path::new(python);
    p.is_absolute() && p.ancestors().skip(1).take(3).any(|d| d.join("pyvenv.cfg").is_file())
}

fn norm(name: &str) -> String {
    name.to_lowercase().replace('_', "-")
}

fn display(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------------------
// Local detection
// ---------------------------------------------------------------------------

struct Local {
    source: Source,
    path: Option<PathBuf>,
    version: Option<String>,
}

async fn local_ytdlp(bin: &str) -> Local {
    let Some(path) = which(bin) else {
        return Local { source: Source::Missing, path: None, version: None };
    };
    let real = real_path(&path);
    let (mut version, mut variant) = (None, String::new());
    if let Ok(o) = run(bin, &["-v"]).await {
        for line in o.stderr.lines().chain(o.stdout.lines()) {
            if let Some(i) = line.find("yt-dlp version ") {
                let tok = line[i + 15..].split_whitespace().next().unwrap_or("");
                version = Some(tok.rsplit('@').next().unwrap_or(tok).to_string());
                if let Some((_, v)) = line.rsplit_once('(') {
                    variant = v.trim_end_matches(')').trim().to_string();
                }
                break;
            }
        }
    }
    let source = if let Source::Brew(f) = source_from_path(&real) {
        // Homebrew's yt-dlp is a pip install inside its own virtualenv; brew must update it.
        Source::Brew(f)
    } else if variant == "pip" {
        match find_pip_python(&path).await {
            Some(python) => {
                let user = is_user_site(&path) && !in_venv(&python);
                Source::Pip { python, user }
            }
            None => Source::Manual,
        }
    } else if variant.starts_with("win") || variant.contains("exe") {
        match source_from_path(&real) {
            Source::Manual => Source::Standalone,
            s => s,
        }
    } else {
        source_from_path(&real)
    };
    Local { source, path: Some(real), version }
}

async fn local_ffmpeg() -> Local {
    let path = winget_ffmpeg_dir().map(|d| d.join("ffmpeg.exe")).or_else(|| which("ffmpeg"));
    let Some(path) = path else {
        return Local { source: Source::Missing, path: None, version: None };
    };
    let real = real_path(&path);
    let version = run(&display(&path), &["-version"]).await.ok().and_then(|o| {
        o.stdout.lines().next().and_then(|l| l.strip_prefix("ffmpeg version ")).map(|r| {
            r.split_whitespace().next().unwrap_or(r).to_string()
        })
    });
    Local { source: source_from_path(&real), path: Some(real), version }
}

async fn local_deno() -> Local {
    let Some(path) = which("deno") else {
        return Local { source: Source::Missing, path: None, version: None };
    };
    let real = real_path(&path);
    let version = run(&display(&path), &["--version"])
        .await
        .ok()
        .and_then(|o| o.stdout.split_whitespace().nth(1).map(str::to_string));
    let source = match source_from_path(&real) {
        Source::Manual => Source::Standalone,
        s => s,
    };
    Local { source, path: Some(real), version }
}

// ---------------------------------------------------------------------------
// Online checks
// ---------------------------------------------------------------------------

/// Asks pip what an eager upgrade of yt-dlp[default] would install, without installing.
async fn pip_plan(python: &str, user: bool) -> Result<Vec<PkgUpdate>, String> {
    let mut args = vec![
        "-m", "pip", "install", "--dry-run", "--report", "-", "--quiet", "--disable-pip-version-check",
        "--no-input", "-U", "--upgrade-strategy", "eager",
    ];
    if user {
        args.push("--user");
    }
    args.push("yt-dlp[default]");
    let list_args = ["-m", "pip", "list", "--format", "json", "--disable-pip-version-check"];
    let (plan, list) = tokio::join!(run(python, &args), run(python, &list_args));
    let plan = plan?;
    if !plan.ok {
        let msg = plan.stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("pip check failed");
        return Err(msg.trim().to_string());
    }
    let report: Value = serde_json::from_str(plan.stdout.trim()).map_err(|_| "Couldn't read pip's report".to_string())?;
    let current: HashMap<String, String> = list
        .ok()
        .and_then(|o| serde_json::from_str::<Vec<Value>>(&o.stdout).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| Some((norm(p.get("name")?.as_str()?), p.get("version")?.as_str()?.to_string())))
        .collect();
    let mut out: Vec<PkgUpdate> = report
        .get("install")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|it| {
                    let md = it.get("metadata")?;
                    let name = md.get("name")?.as_str()?.to_string();
                    let to = md.get("version")?.as_str()?.to_string();
                    Some(PkgUpdate { from: current.get(&norm(&name)).cloned(), name, to })
                })
                .collect()
        })
        .unwrap_or_default();
    // yt-dlp first, then alphabetical.
    out.sort_by_key(|p| (norm(&p.name) != "yt-dlp", norm(&p.name)));
    Ok(out)
}

async fn check_ytdlp(bin: String, online: bool) -> Component {
    let local = local_ytdlp(&bin).await;
    let mut c = Component {
        id: "ytdlp".into(),
        name: "yt-dlp".into(),
        role: "Finds and downloads the videos".into(),
        installed: local.version.clone(),
        source: local.source.label().into(),
        path: local.path.as_deref().map(display),
        ..Default::default()
    };
    match &local.source {
        Source::Missing => {
            offer_install(&mut c, "Required.");
            return c;
        }
        Source::Manual => {
            c.note = Some("Installed in a way TubeGrab can't update automatically.".into());
        }
        _ => {}
    }
    if !online {
        return c;
    }
    match &local.source {
        Source::Pip { python, user } => match pip_plan(python, *user).await {
            Ok(pkgs) => {
                c.latest = pkgs
                    .iter()
                    .find(|p| norm(&p.name) == "yt-dlp")
                    .map(|p| p.to.clone())
                    .or_else(|| c.installed.clone());
                c.update_available = !pkgs.is_empty();
                c.packages = pkgs;
            }
            Err(e) => {
                c.error = Some(e);
                c.latest = github_latest("yt-dlp/yt-dlp").await;
            }
        },
        Source::Winget(id) => c.latest = winget_latest(id).await,
        Source::Brew(f) => c.latest = brew_latest(f).await,
        _ => c.latest = github_latest("yt-dlp/yt-dlp").await,
    }
    if c.packages.is_empty() {
        if let (Some(l), Some(i)) = (&c.latest, &c.installed) {
            c.update_available = is_newer(l, i);
        }
    }
    if c.update_available && local.source.updatable() {
        c.action = Some("update".into());
        c.action_label = Some("Update".into());
    }
    c
}

async fn check_ffmpeg(online: bool) -> Component {
    let local = local_ffmpeg().await;
    let shown = local
        .version
        .as_deref()
        .map(|v| v.split(|ch: char| ch != '.' && !ch.is_ascii_digit()).next().unwrap_or(v).to_string())
        .filter(|v| !v.is_empty())
        .or(local.version.clone());
    let mut c = Component {
        id: "ffmpeg".into(),
        name: "FFmpeg".into(),
        role: "Merges video + audio, converts audio, cuts clips".into(),
        installed: shown,
        source: local.source.label().into(),
        path: local.path.as_deref().map(display),
        ..Default::default()
    };
    if let Source::Missing = local.source {
        offer_install(&mut c, "Required for HD video, audio conversion and clips.");
        return c;
    }
    if !online {
        return c;
    }
    let gyan = local.version.as_deref().is_some_and(|v| v.contains("gyan"));
    c.latest = match &local.source {
        Source::Winget(id) => winget_latest(id).await,
        Source::Brew(f) => brew_latest(f).await,
        _ if gyan => fetch("https://www.gyan.dev/ffmpeg/builds/release-version").await,
        _ => None,
    };
    if let (Some(l), Some(i)) = (&c.latest, &c.installed) {
        c.update_available = is_newer(l, i);
    }
    if c.update_available {
        if local.source.updatable() {
            c.action = Some("update".into());
            c.action_label = Some("Update".into());
        } else if installer() == Some(Installer::Winget) {
            // TubeGrab prefers the winget copy (proc::winget_ffmpeg_dir), so installing one fixes updates for good.
            c.action = Some("install".into());
            c.action_label = Some("Install updatable copy".into());
            c.note = Some(
                "This copy was installed manually, so updating it in place needs admin rights. \
                 TubeGrab can install an up-to-date copy with winget (no admin needed) and use it from then on."
                    .into(),
            );
        }
    }
    c
}

async fn check_deno(online: bool) -> Component {
    let local = local_deno().await;
    let mut c = Component {
        id: "deno".into(),
        name: "Deno".into(),
        role: "JavaScript runtime yt-dlp needs to unlock YouTube formats".into(),
        installed: local.version.clone(),
        source: local.source.label().into(),
        path: local.path.as_deref().map(display),
        ..Default::default()
    };
    if let Source::Missing = local.source {
        offer_install(&mut c, "Recommended: without it some YouTube formats may be missing.");
        return c;
    }
    if !online {
        return c;
    }
    c.latest = match &local.source {
        Source::Winget(id) => winget_latest(id).await,
        Source::Brew(f) => brew_latest(f).await,
        _ => fetch("https://dl.deno.land/release-latest.txt").await.map(|v| v.trim_start_matches('v').to_string()),
    };
    if let (Some(l), Some(i)) = (&c.latest, &c.installed) {
        c.update_available = is_newer(l, i);
    }
    if c.update_available && local.source.updatable() {
        c.action = Some("update".into());
        c.action_label = Some("Update".into());
    }
    c
}

#[tauri::command]
pub async fn check_components(ytdlp_path: Option<String>, online: bool) -> Vec<Component> {
    let bin = ytdlp_bin(&ytdlp_path);
    let (y, f, d) = tokio::join!(check_ytdlp(bin, online), check_ffmpeg(online), check_deno(online));
    vec![y, f, d]
}

// ---------------------------------------------------------------------------
// Updating
// ---------------------------------------------------------------------------

fn winget_args(verb: &str, id: &str) -> Vec<String> {
    [verb, "--id", id, "-e", "--silent", "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out
}

fn spawn_reader<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    mut r: R,
    log: Channel<String>,
    tail: Arc<Mutex<VecDeque<String>>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut buf = [0u8; 4096];
        let mut pending: Vec<u8> = Vec::new();
        let mut last_progress = Instant::now() - Duration::from_secs(1);
        let emit = |raw: &[u8], last_progress: &mut Instant| {
            let line = strip_ansi(&String::from_utf8_lossy(raw));
            let line = line.trim();
            if line.is_empty() || line.chars().all(|c| "-\\|/ ".contains(c)) {
                return;
            }
            let progress = line.contains('█') || line.contains('▒');
            if progress {
                if last_progress.elapsed() < Duration::from_millis(300) {
                    return;
                }
                *last_progress = Instant::now();
            } else {
                let mut t = tail.lock().unwrap();
                t.push_back(line.to_string());
                if t.len() > 40 {
                    t.pop_front();
                }
            }
            let _ = log.send(line.to_string());
        };
        loop {
            match r.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        if b == b'\n' || b == b'\r' {
                            emit(&pending, &mut last_progress);
                            pending.clear();
                        } else {
                            pending.push(b);
                        }
                    }
                }
            }
        }
        if !pending.is_empty() {
            emit(&pending, &mut last_progress);
        }
    })
}

async fn stream(bin: &str, args: &[String], log: &Channel<String>) -> Result<(i32, Vec<String>), String> {
    let _ = log.send(format!("> {} {}", Path::new(bin).file_name().map(|f| f.to_string_lossy()).unwrap_or_default(), args.join(" ")));
    let mut child = command(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(bin, e))?;
    let tail = Arc::new(Mutex::new(VecDeque::new()));
    let a = spawn_reader(child.stdout.take().unwrap(), log.clone(), tail.clone());
    let b = spawn_reader(child.stderr.take().unwrap(), log.clone(), tail.clone());
    let status = child.wait().await.map_err(|e| e.to_string())?;
    let _ = tokio::join!(a, b);
    let tail: Vec<String> = tail.lock().unwrap().iter().cloned().collect();
    Ok((status.code().unwrap_or(-1), tail))
}

fn failure(tail: &[String]) -> String {
    tail.iter()
        .rev()
        .find(|l| l.to_lowercase().contains("error"))
        .or_else(|| tail.last())
        .cloned()
        .unwrap_or_else(|| "The update failed".into())
}

#[tauri::command]
pub async fn update_component(
    id: String,
    action: String,
    ytdlp_path: Option<String>,
    on_log: Channel<String>,
) -> Result<String, String> {
    let install = action == "install";
    let (bin, args): (String, Vec<String>) = match id.as_str() {
        "ytdlp" | "ffmpeg" | "deno" if install => install_command(&id)?,
        "ytdlp" => {
            let bin = ytdlp_bin(&ytdlp_path);
            match local_ytdlp(&bin).await.source {
                Source::Pip { python, user } => {
                    let mut a: Vec<String> = [
                        "-m", "pip", "install", "--upgrade", "--upgrade-strategy", "eager", "--disable-pip-version-check",
                        "--no-input", "--progress-bar", "off",
                    ]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                    if user {
                        a.push("--user".into());
                    }
                    a.push("yt-dlp[default]".into());
                    (python, a)
                }
                Source::Winget(wid) => ("winget".into(), winget_args("upgrade", &wid)),
                Source::Scoop(app) => ("scoop".into(), vec!["update".into(), app]),
                Source::Brew(f) => ("brew".into(), vec!["upgrade".into(), f]),
                Source::Standalone => (bin, vec!["-U".into()]),
                _ => return Err("This yt-dlp install can't be updated automatically.".into()),
            }
        }
        "ffmpeg" => match local_ffmpeg().await.source {
            Source::Winget(wid) => ("winget".into(), winget_args("upgrade", &wid)),
            Source::Scoop(app) => ("scoop".into(), vec!["update".into(), app]),
                Source::Brew(f) => ("brew".into(), vec!["upgrade".into(), f]),
            _ => return Err("This FFmpeg can't be updated automatically.".into()),
        },
        "deno" => match local_deno().await.source {
            Source::Winget(wid) => ("winget".into(), winget_args("upgrade", &wid)),
            Source::Scoop(app) => ("scoop".into(), vec!["update".into(), app]),
                Source::Brew(f) => ("brew".into(), vec!["upgrade".into(), f]),
            Source::Standalone => ("deno".into(), vec!["upgrade".into()]),
            _ => return Err("This Deno install can't be updated automatically.".into()),
        },
        _ => return Err("Unknown component".into()),
    };

    let (code, tail) = stream(&bin, &args, &on_log).await?;
    match code {
        0 => Ok(if install { "Installed".into() } else { "Updated".into() }),
        WINGET_NO_UPGRADE => Ok("Already up to date".into()),
        WINGET_ALREADY_INSTALLED => Ok("Already installed".into()),
        _ => Err(failure(&tail)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("2026.12.01", "2026.11.23"));
        assert!(!is_newer("2026.11.23", "2026.11.23"));
        assert!(is_newer("9.1", "8.0"));
        assert!(is_newer("8.0.1", "8.0"));
        assert!(!is_newer("2.9.8", "2.9.8"));
        assert!(!is_newer("", "1.0"));
    }

    #[test]
    #[cfg(windows)] // winget and scoop paths only exist on Windows
    fn winget_paths() {
        let p = Path::new(r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\DenoLand.Deno_Microsoft.Winget.Source_8wekyb3d8bbwe\deno.exe");
        assert_eq!(winget_id(p).as_deref(), Some("DenoLand.Deno"));
        let s = Path::new(r"C:\Users\a\scoop\apps\ffmpeg\current\bin\ffmpeg.exe");
        assert_eq!(scoop_app(s).as_deref(), Some("ffmpeg"));
        assert!(winget_id(Path::new(r"C:\Program Files\ffmpeg\bin\ffmpeg.exe")).is_none());
    }

    #[test]
    fn brew_paths() {
        let p = Path::new("/opt/homebrew/Cellar/yt-dlp/2026.11.23/libexec/bin/yt-dlp");
        assert_eq!(brew_formula(p).as_deref(), Some("yt-dlp"));
        let p = Path::new("/usr/local/Cellar/ffmpeg/8.0_1/bin/ffmpeg");
        assert!(matches!(source_from_path(p), Source::Brew(f) if f == "ffmpeg"));
        assert!(brew_formula(Path::new("/usr/local/bin/ffmpeg")).is_none());
    }

    #[test]
    fn shebangs() {
        assert_eq!(shebang_python("/usr/bin/env python3").as_deref(), Some("python3"));
        assert_eq!(shebang_python("/usr/bin/env node"), None);
        assert_eq!(shebang_python("/nonexistent/venv/bin/python3.12"), None);
    }

    #[test]
    fn user_site() {
        assert!(is_user_site(Path::new(r"C:\Users\a\AppData\Roaming\Python\Python313\Scripts\yt-dlp.exe")));
        assert!(is_user_site(Path::new("/Users/a/Library/Python/3.12/bin/yt-dlp")));
        assert!(!is_user_site(Path::new("/opt/homebrew/bin/yt-dlp")));
    }

    /// Live check against this machine: `cargo test live_check -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_check() {
        let t = Instant::now();
        let c = check_components(None, false).await;
        println!("local: {:?}", t.elapsed());
        println!("{}", serde_json::to_string_pretty(&c).unwrap());
        let t = Instant::now();
        let c = check_components(None, true).await;
        println!("online: {:?}", t.elapsed());
        println!("{}", serde_json::to_string_pretty(&c).unwrap());
    }

    /// Exercises the streaming update path with a no-op (Deno is already current):
    /// `cargo test live_update_noop -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_update_noop() {
        let ch: Channel<String> = Channel::new(|body| {
            if let tauri::ipc::InvokeResponseBody::Json(j) = body {
                println!("log: {j}");
            }
            Ok(())
        });
        let r = update_component("deno".into(), "update".into(), None, ch).await;
        println!("result: {r:?}");
        assert!(r.is_ok());
    }

    #[test]
    fn ansi() {
        assert_eq!(strip_ansi("\x1b[32mok\x1b[0m done"), "ok done");
    }
}
