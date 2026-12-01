# TubeGrab

A fast, lightweight video downloader for **Windows and macOS**, built with **Tauri 2 + Rust + Svelte 5** and powered by **yt-dlp** and **FFmpeg**. Free and open source under the [MIT License](LICENSE).

> TubeGrab is not affiliated with, endorsed by, or connected to YouTube or Google. Only download content you own or have permission to download, and follow the terms of the sites you use.

## Features

- **Single downloads**: paste a link and the preview loads right away (thumbnail, channel, views, available resolutions).
- **Audio only**: MP3, M4A, Opus, FLAC or WAV, with a bitrate picker.
- **Download a section**: drag the range slider or type start/end times. Optional frame-accurate cuts.
- **Batch**: paste any number of links (one per line). Playlist and channel links in a batch download in full.
- **Channel & playlist browser**: paste a channel or playlist URL. Videos stream into a list that stays smooth with thousands of entries. Filter, sort and multi-select, then **Download N**. Has Videos / Shorts / Live / Playlists tabs, and you can open a playlist to browse inside it.
- **Queue**: 1–8 downloads at once with live progress, speed and time left. Cancel, retry, play the file or show it in its folder. Progress also shows on the taskbar (Windows) or Dock (macOS) icon.
- **Browser extension hand-off** via the `tubegrab://` protocol. Links from the browser go into the window that's already open.
- **Drag & drop** a link onto the window, or paste (**Ctrl+V** / **⌘V**) anywhere on the Download page.
- **Extras**: embed metadata, thumbnail, chapters and subtitles; skip sponsor segments (SponsorBlock); speed limit; browser cookies for age-restricted videos; light and dark themes.
- **Guided setup and one-click updates**: TubeGrab finds yt-dlp, FFmpeg and Deno however you installed them, installs what's missing, and keeps them updated. Nothing installs until you click.

Keyboard: **Ctrl+1/2/3** (⌘1/2/3 on Mac) switch screens, **Ctrl+,** (⌘,) opens Settings, **Esc** clears the selection.

## Install

Download from the [TubeGrab website](https://tubegrab-snowy.vercel.app) or the [Releases page](https://github.com/joy-deb-nath/TubeGrab/releases).

| Platform | File |
| --- | --- |
| Windows 10/11 | `TubeGrab_x.y.z_x64-setup.exe` (per-user install, no admin needed) or `.msi` |
| macOS 11+ (Apple Silicon and Intel) | `TubeGrab_x.y.z_universal.dmg` (open it and drag TubeGrab to Applications) |

**First launch.** TubeGrab opens a setup screen showing the tools it needs and installs any that are missing:

| Tool | Why | Installed with |
| --- | --- | --- |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | finds and downloads the videos (required) | winget on Windows, Homebrew on macOS |
| [FFmpeg](https://ffmpeg.org) | merges video + audio, converts audio, cuts clips (required) | winget / Homebrew |
| [Deno](https://deno.com) | lets yt-dlp unlock some YouTube formats (recommended) | winget / Homebrew |

On macOS, TubeGrab uses [Homebrew](https://brew.sh) to install tools. If you don't have Homebrew, the setup screen shows the one command that installs it. You can reopen the setup screen any time from Settings → *Setup guide*.

### "Windows protected your PC" / "TubeGrab can't be opened"

Release builds aren't signed with a paid certificate yet, so your OS warns you the first time:

- **Windows (SmartScreen)**: click **More info → Run anyway**.
- **macOS (Gatekeeper)**: open the app once, then go to **System Settings → Privacy & Security** and click **Open Anyway** next to the TubeGrab message. If macOS says the app "is damaged", run `xattr -dr com.apple.quarantine /Applications/TubeGrab.app` in Terminal.

## Build from source

Requirements: [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 20+, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS (WebView2 on Windows, which Windows 11 already has; Xcode Command Line Tools on macOS).

```sh
npm install
npm run app:dev      # dev mode with hot reload
npm run app:build    # optimized build + installers
```

Installers end up in `src-tauri/target/release/bundle/`: `nsis/` and `msi/` on Windows, `macos/` and `dmg/` on macOS. A universal macOS build needs both Rust targets:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

Checks: `npm run check` (Svelte/TypeScript) and `cargo test` in `src-tauri/`.

### Releasing

Push a tag like `v1.0.1` and the [Release workflow](.github/workflows/release.yml) builds Windows and macOS installers and attaches them to a draft GitHub Release. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` first.

macOS builds are ad-hoc signed by default. To sign and notarize with an Apple Developer ID, add the `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` repository secrets. The workflow passes them to Tauri when they exist.

## Browser extension

A starter Manifest V3 extension for Chrome, Edge and Brave is in [`extension/`](extension/). It adds a toolbar button, a right-click menu and Alt+Shift+D. To load it, open `chrome://extensions`, turn on **Developer mode**, click **Load unpacked** and pick the `extension` folder. The browser asks once to allow opening TubeGrab; tick "Always allow".

| Link | What happens |
| --- | --- |
| `tubegrab://open?url=<encoded>` | Shows the video in the app. Channels and playlists open in the browser view. |
| `tubegrab://download?url=<encoded>&mode=audio` | Queues it right away (`mode` = `video` or `audio`, optional). |
| `tubegrab://batch?url=<a>&url=<b>` | Puts several links into Batch. |

Always encode the URL with `encodeURIComponent`. In Settings, **Start downloads immediately** makes every `open` link queue straight away too.

On Windows the app registers `tubegrab://` for your user the first time it starts. On macOS the protocol is registered by the installed app bundle, so links only work from the installed app (in `/Applications`), not from `npm run app:dev`.

## Project layout

```
src/                     Svelte UI
  App.svelte             shell: sidebar, drag & drop, deep links, shortcuts
  lib/views/             Home (single + batch), Browse, Queue, Settings
  lib/components/        Setup (first-run screen), Updates, TitleBar, ...
  lib/queue.svelte.ts    download scheduler + persistence + taskbar progress
  lib/state.svelte.ts    settings, navigation, toasts
  lib/platform.ts        macOS vs Windows shortcuts and labels
src-tauri/src/
  lib.rs                 plugins, single instance, deep links, file/folder commands
  ytdlp.rs               typed yt-dlp wrapper: probe, streamed listing, downloads, cancel
  updater.rs             detects install sources, checks versions, installs/updates (pip, winget, scoop, Homebrew)
  proc.rs                process spawning, tool lookup on PATH and package-manager folders
src-tauri/tauri.macos.conf.json   macOS window style (native traffic lights)
extension/               starter Chromium extension
```

The UI never sends raw command-line arguments. It sends a typed request, and Rust builds the yt-dlp arguments, so a URL can't inject extra options. yt-dlp runs with no console window, and cancelling stops yt-dlp together with its FFmpeg child processes.

## Troubleshooting

- **"Sign in to confirm you're not a bot" / failed downloads**: Settings → *Check for updates* → *Update all*. YouTube changes often.
- **yt-dlp "not found" on macOS even though it's installed**: TubeGrab looks in your PATH plus `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin` and `~/.deno/bin`. If yours is somewhere else, set its full path in Settings → *Advanced*.
- **FFmpeg shows "manual install" (Windows)**: a copy installed by hand under Program Files can't be updated without admin rights. *Install updatable copy* adds `Gyan.FFmpeg` through winget for your user only. TubeGrab then always uses that copy and can keep it updated. Your original copy isn't touched.
- **Updates are greyed out**: finish or cancel active downloads first. The tools are locked while yt-dlp is using them.
- **Age-restricted or members-only videos**: Settings → *Use browser cookies*. On Windows, close Chrome or Edge first, because Windows locks their cookie file. On macOS, Chrome-based browsers ask for Keychain access, and Safari needs Full Disk Access for TubeGrab.
- **Clips show "Cutting section…" with no percentage**: that's expected. yt-dlp hands section downloads to FFmpeg, which doesn't report progress.

## Contributing

Bug reports and pull requests are welcome. Please open an [issue](https://github.com/joy-deb-nath/TubeGrab/issues) first for bigger changes. Run `npm run check` and `cargo test` before sending a PR.

## License

[MIT](LICENSE) © 2026 Joy Deb Nath. yt-dlp, FFmpeg and Deno are separate projects under their own licenses. TubeGrab doesn't bundle them; it uses the copies installed on your computer.
