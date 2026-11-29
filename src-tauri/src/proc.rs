//! Process helpers shared by the yt-dlp wrapper and the updater.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `%LOCALAPPDATA%\Microsoft\WinGet\Links` — where winget puts portable apps' commands.
pub fn winget_links() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Microsoft").join("WinGet").join("Links"))
}

/// Folders where package managers put commands but that a GUI app's PATH may
/// lack. On macOS, apps opened from Finder or the Dock get only
/// `/usr/bin:/bin:/usr/sbin:/sbin`, so Homebrew, pipx and Deno installs would
/// otherwise look missing.
fn extra_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(links) = winget_links() {
        v.push(links);
    }
    if cfg!(unix) {
        if cfg!(target_os = "macos") {
            v.push(PathBuf::from("/opt/homebrew/bin")); // Homebrew on Apple Silicon
        }
        v.push(PathBuf::from("/usr/local/bin")); // Homebrew on Intel, manual installs
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            v.push(home.join(".local").join("bin")); // pipx, pip --user
            v.push(home.join(".deno").join("bin")); // Deno's install script
        }
    }
    v
}

/// PATH plus the package-manager folders above, so tools are found even when
/// the app was launched without a shell, or installed while it was running.
pub fn search_path() -> OsString {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for d in extra_dirs() {
        if !dirs.iter().any(|x| x == &d) {
            dirs.push(d);
        }
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

/// Resolves a program name against PATH (with PATHEXT), like `where`.
pub fn which(program: &str) -> Option<PathBuf> {
    let p = Path::new(program);
    if p.components().count() > 1 || p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    let exts: Vec<String> = if cfg!(windows) {
        let mut v = vec![String::new()];
        v.extend(
            std::env::var("PATHEXT")
                .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
                .split(';')
                .filter(|e| !e.is_empty())
                .map(|e| e.to_ascii_lowercase()),
        );
        v
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&search_path()) {
        for ext in &exts {
            let cand = dir.join(format!("{program}{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Follows symlinks (winget links) to the real file.
pub fn real_path(p: &Path) -> PathBuf {
    std::fs::canonicalize(p)
        .map(|c| {
            // Strip the \\?\ verbatim prefix for display.
            let s = c.to_string_lossy();
            PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
        })
        .unwrap_or_else(|_| p.to_path_buf())
}

/// A winget-managed FFmpeg takes priority: it's the copy that can be updated.
pub fn winget_ffmpeg_dir() -> Option<PathBuf> {
    let links = winget_links()?;
    links.join("ffmpeg.exe").exists().then_some(links)
}

pub fn ffmpeg_bin() -> String {
    winget_ffmpeg_dir()
        .map(|d| d.join("ffmpeg.exe").to_string_lossy().into_owned())
        .unwrap_or_else(|| "ffmpeg".into())
}

/// A hidden-console command with UTF-8 Python output and the extended PATH.
pub fn command(program: &str) -> Command {
    let resolved = which(program).map(|p| p.into_os_string()).unwrap_or_else(|| program.into());
    let mut c = Command::new(resolved);
    c.env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .env("PATH", search_path())
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    // Own process group, so cancelling can stop yt-dlp and its FFmpeg children together.
    #[cfg(unix)]
    c.process_group(0);
    c
}

pub fn spawn_error(bin: &str, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        format!("Couldn't find '{bin}'. Install it or set its path in Settings.")
    } else {
        format!("Failed to start {bin}: {e}")
    }
}
