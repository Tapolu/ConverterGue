#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;

use convertergue_core::{ConvertError, ErrorCode, Format, Options, Queue, Route, Snapshot, routes};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    routes: &'static [Route],
}

#[derive(Deserialize)]
struct StartRequest {
    id: u64,
    target: Format,
    quality: Option<u8>,
    delimiter: Option<char>,
}

fn internal(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::InternalError, e.to_string())
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        routes: routes(),
    }
}

#[tauri::command]
fn snapshot(queue: State<'_, Queue>) -> Snapshot {
    queue.snapshot()
}

/// Dialog dibuka dari Rust supaya WebView tidak pernah memegang path file.
#[tauri::command]
async fn pick_files(app: AppHandle) -> Result<(), ConvertError> {
    let picked = app.dialog().file().blocking_pick_files();
    let paths = picked
        .into_iter()
        .flatten()
        .map(|f| f.into_path().map_err(internal))
        .collect::<Result<Vec<_>, _>>()?;
    app.state::<Queue>().add(paths);
    Ok(())
}

#[tauri::command]
async fn pick_output_dir(app: AppHandle) -> Result<(), ConvertError> {
    if let Some(dir) = app.dialog().file().blocking_pick_folder() {
        let dir = dir.into_path().map_err(internal)?;
        app.state::<Queue>().set_output_dir(Some(dir));
    }
    Ok(())
}

#[tauri::command]
fn reset_output_dir(queue: State<'_, Queue>) {
    queue.set_output_dir(None);
}

#[tauri::command]
fn start_jobs(queue: State<'_, Queue>, requests: Vec<StartRequest>) -> Result<(), ConvertError> {
    queue.start(requests.into_iter().map(|r| {
        let options = Options {
            quality: r.quality,
            delimiter: r.delimiter,
        };
        (r.id, r.target, options)
    }))
}

#[tauri::command]
fn cancel_jobs(queue: State<'_, Queue>, ids: Vec<u64>) {
    queue.cancel(&ids);
}

#[tauri::command]
fn remove_jobs(queue: State<'_, Queue>, ids: Vec<u64>) {
    queue.remove(&ids);
}

#[tauri::command]
fn reveal_output(queue: State<'_, Queue>, id: u64) -> Result<(), ConvertError> {
    match queue.output(id) {
        Some(path) if path.exists() => {
            tauri_plugin_opener::reveal_item_in_dir(path).map_err(internal)
        }
        _ => Err(ConvertError::new(
            ErrorCode::NotFound,
            "file hasil sudah dipindah atau dihapus",
        )),
    }
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            app.manage(Queue::new(move |snapshot| {
                // Gagal hanya kalau jendela sudah ditutup; tidak ada yang perlu diberi tahu.
                let _ = handle.emit("snapshot", snapshot);
            }));
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::DragDrop(event) = event else {
                return;
            };
            match event {
                DragDropEvent::Enter { .. } => {
                    let _ = window.emit("dragging", true);
                }
                DragDropEvent::Leave => {
                    let _ = window.emit("dragging", false);
                }
                DragDropEvent::Drop { paths, .. } => {
                    let _ = window.emit("dragging", false);
                    let queue = window.state::<Queue>().inner().clone();
                    let paths = paths.clone();
                    // Deteksi membaca disk, jangan tahan thread utama.
                    std::thread::spawn(move || queue.add(paths));
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            snapshot,
            pick_files,
            pick_output_dir,
            reset_output_dir,
            start_jobs,
            cancel_jobs,
            remove_jobs,
            reveal_output
        ])
        .build(tauri::generate_context!())
        .expect("aplikasi gagal dijalankan");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Beri kesempatan membersihkan file sementara sebelum proses mati.
            app.state::<Queue>().shutdown(Duration::from_secs(3));
        }
    });
}
