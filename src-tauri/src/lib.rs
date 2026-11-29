mod proc;
mod updater;
mod ytdlp;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn focus_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Deep links that arrived as launch arguments (cold start from the browser extension).
#[tauri::command]
fn startup_links(app: AppHandle) -> Vec<String> {
    app.deep_link()
        .get_current()
        .ok()
        .flatten()
        .map(|urls| urls.iter().map(|u| u.to_string()).collect())
        .unwrap_or_default()
}

#[tauri::command]
fn default_download_dir(app: AppHandle) -> String {
    app.path()
        .download_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[tauri::command]
async fn pick_folder(app: AppHandle, start: Option<String>) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Choose download folder");
    if let Some(s) = start.filter(|s| !s.is_empty()) {
        dialog = dialog.set_directory(s);
    }
    dialog.pick_folder(move |p| {
        let _ = tx.send(p.map(|p| p.to_string()));
    });
    rx.await.ok().flatten()
}

#[tauri::command]
fn open_path(app: AppHandle, path: String) -> Result<(), String> {
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_path(app: AppHandle, path: String) -> Result<(), String> {
    if std::path::Path::new(&path).is_dir() {
        return app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string());
    }
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only web links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch (e.g. from the browser extension)
        // hands its deep link to the running instance instead of opening a new window.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            focus_main(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(ytdlp::Procs::default())
        .setup(|app| {
            // Registers tubegrab:// for the current user, so even a portable
            // copy of the exe works with the browser extension.
            #[cfg(any(windows, target_os = "linux"))]
            {
                let _ = app.deep_link().register_all();
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                let urls: Vec<String> = event.urls().iter().map(|u| u.to_string()).collect();
                let _ = handle.emit("deep-link", urls);
                focus_main(&handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<ytdlp::Procs>().cancel_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            startup_links,
            default_download_dir,
            pick_folder,
            open_path,
            reveal_path,
            open_url,
            ytdlp::check_tools,
            ytdlp::probe,
            ytdlp::list_entries,
            ytdlp::start_download,
            ytdlp::cancel_job,
            updater::check_components,
            updater::update_component,
            updater::setup_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TubeGrab");
}
