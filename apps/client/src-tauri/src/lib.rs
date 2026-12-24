#[cfg(mobile)]
mod mobile;
mod transfer;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc::sync_channel},
    time::Duration,
};

use convertergue_core::{
    ConvertError, ErrorCode, Format, HistoryItem, Lang, MediaEngine, Options, Preset, Queue, Route,
    Settings, Snapshot, Store, lang, routes, set_lang,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

/// Jeda minimum antar pengiriman daftar ke UI.
const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(100);

type Storage<'a> = State<'a, Arc<Store>>;

/// Alasan penyimpanan lokal tidak bisa dibuka. App tetap jalan dengan penyimpanan sementara.
struct StorageError(Option<String>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: &'static str,
    platform: &'static str,
    routes: Vec<Route>,
    settings: Settings,
    storage_error: Option<String>,
    background_image: Option<String>,
}

/// FFmpeg yang aktif, dan yang ditemukan tapi belum disetujui.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaStatus {
    path: Option<PathBuf>,
    version: Option<String>,
    license: Option<&'static str>,
    found: Option<PathBuf>,
    /// FFmpeg pernah diaktifkan, tapi sekarang tidak bisa dipakai.
    error: Option<String>,
}

#[derive(Deserialize)]
struct StartRequest {
    id: u64,
    target: Format,
    options: Options,
}

fn internal(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::InternalError, e.to_string())
}

/// Fitur yang di HP belum ada (docs/ANDROID.md).
fn desktop_only() -> Result<(), ConvertError> {
    if cfg!(desktop) {
        return Ok(());
    }
    Err(ConvertError::new(
        ErrorCode::InternalError,
        match lang() {
            Lang::Id => "belum tersedia di Android",
            Lang::En => "not available on Android yet",
        },
    ))
}

#[tauri::command]
fn app_info(store: Storage, error: State<StorageError>) -> Result<AppInfo, ConvertError> {
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        routes: routes()
            .iter()
            .filter(|r| !cfg!(mobile) || transfer::works_on_mobile(r))
            .copied()
            .collect(),
        settings: store.settings()?,
        storage_error: error.0.clone(),
        background_image: store.background_image()?,
    })
}

#[tauri::command]
fn save_settings(
    store: Storage,
    queue: State<Queue>,
    settings: Settings,
) -> Result<(), ConvertError> {
    store.set_settings(&settings)?;
    set_lang(settings.lang);
    // Catatan rute di snapshot ikut bahasa yang baru.
    queue.refresh();
    Ok(())
}

/// Gambar dipilih lewat dialog di Rust, sama seperti file lain: WebView tidak memegang path.
#[tauri::command]
async fn pick_background(app: AppHandle) -> Result<(), ConvertError> {
    desktop_only()?;
    let Some(file) = app.dialog().file().blocking_pick_file() else {
        return Ok(());
    };
    let file = file.into_path().map_err(internal)?;
    app.state::<Arc<Store>>().set_background_image(Some(&file))
}

#[tauri::command]
fn remove_background(store: Storage) -> Result<(), ConvertError> {
    store.set_background_image(None)
}

#[tauri::command]
fn presets(store: Storage) -> Result<Vec<Preset>, ConvertError> {
    store.presets()
}

#[tauri::command]
fn save_preset(
    store: Storage,
    name: String,
    target: Format,
    options: Options,
) -> Result<(), ConvertError> {
    store.save_preset(&name, target, &options)
}

#[tauri::command]
fn delete_preset(store: Storage, id: i64) -> Result<(), ConvertError> {
    store.delete_preset(id)
}

#[tauri::command]
fn history(store: Storage) -> Result<Vec<HistoryItem>, ConvertError> {
    store.history()
}

#[tauri::command]
fn clear_history(store: Storage) -> Result<(), ConvertError> {
    store.clear_history()
}

/// Async supaya proses FFmpeg tidak menahan thread utama.
#[tauri::command]
async fn media_status(app: AppHandle) -> Result<MediaStatus, ConvertError> {
    let store = app.state::<Arc<Store>>();
    let engine = app.state::<Queue>().media();
    let chosen = store.media_path()?;
    let error = match (&engine, &chosen) {
        (None, Some(path)) => MediaEngine::open(path).err().map(|e| e.message),
        _ => None,
    };
    Ok(MediaStatus {
        path: chosen,
        version: engine.as_ref().map(|e| e.version().to_owned()),
        license: engine.as_ref().map(|e| e.license()),
        found: MediaEngine::find(),
        error,
    })
}

fn enable_media(app: &AppHandle, path: &Path) -> Result<(), ConvertError> {
    let engine = MediaEngine::open(path)?;
    app.state::<Arc<Store>>().set_media_path(Some(path))?;
    app.state::<Queue>().set_media(Some(Arc::new(engine)));
    Ok(())
}

/// Memakai FFmpeg di lokasi umum. Path-nya dicari ulang di sini, bukan dikirim oleh WebView.
#[tauri::command]
async fn use_found_media(app: AppHandle) -> Result<(), ConvertError> {
    enable_media(&app, &MediaEngine::find().unwrap_or_default())
}

#[tauri::command]
async fn pick_media(app: AppHandle) -> Result<(), ConvertError> {
    desktop_only()?;
    if let Some(file) = app.dialog().file().blocking_pick_file() {
        enable_media(&app, &file.into_path().map_err(internal)?)?;
    }
    Ok(())
}

/// Alamatnya tetap di sini, jadi WebView tidak bisa membuka alamat lain.
#[tauri::command]
fn open_ffmpeg_site() -> Result<(), ConvertError> {
    tauri_plugin_opener::open_url("https://ffmpeg.org/download.html", None::<&str>)
        .map_err(internal)
}

#[tauri::command]
fn remove_media(store: Storage, queue: State<Queue>) -> Result<(), ConvertError> {
    store.set_media_path(None)?;
    queue.set_media(None);
    Ok(())
}

#[tauri::command]
fn snapshot(queue: State<'_, Queue>) -> Snapshot {
    visible(queue.snapshot())
}

fn visible(snapshot: Snapshot) -> Snapshot {
    if cfg!(mobile) {
        transfer::for_mobile(snapshot)
    } else {
        snapshot
    }
}

/// Dialog dibuka dari Rust supaya WebView tidak pernah memegang path file.
#[cfg(desktop)]
#[tauri::command]
async fn pick_files(app: AppHandle, folders: bool) -> Result<(), ConvertError> {
    let dialog = app.dialog().file();
    let picked = if folders {
        dialog.blocking_pick_folders()
    } else {
        dialog.blocking_pick_files()
    };
    let paths = picked
        .into_iter()
        .flatten()
        .map(|f| f.into_path().map_err(internal))
        .collect::<Result<Vec<_>, _>>()?;
    app.state::<Queue>().add(paths);
    Ok(())
}

#[cfg(desktop)]
#[tauri::command]
async fn pick_output_dir(app: AppHandle) -> Result<(), ConvertError> {
    if let Some(dir) = app.dialog().file().blocking_pick_folder() {
        let dir = dir.into_path().map_err(internal)?;
        app.state::<Queue>().set_output_dir(Some(dir));
    }
    Ok(())
}

// Dialog folder tidak ada di HP.
#[cfg(mobile)]
#[tauri::command]
async fn pick_files(app: AppHandle, folders: bool) -> Result<(), ConvertError> {
    if folders {
        return desktop_only();
    }
    mobile::pick_files(&app)
}

#[cfg(mobile)]
#[tauri::command]
async fn save_output(app: AppHandle, id: u64) -> Result<bool, ConvertError> {
    mobile::save_output(&app, id)
}

#[cfg(desktop)]
#[tauri::command]
fn save_output() -> Result<bool, ConvertError> {
    Err(internal("hanya untuk Android"))
}

#[cfg(mobile)]
#[tauri::command]
fn pick_output_dir() -> Result<(), ConvertError> {
    desktop_only()
}

#[tauri::command]
fn reset_output_dir(queue: State<'_, Queue>) -> Result<(), ConvertError> {
    // Di HP folder tujuan dikunci ke cache app.
    if cfg!(desktop) {
        queue.set_output_dir(None);
        return Ok(());
    }
    desktop_only()
}

#[tauri::command]
fn start_jobs(queue: State<'_, Queue>, requests: Vec<StartRequest>) -> Result<(), ConvertError> {
    if cfg!(mobile) {
        // Rute yang disembunyikan juga tidak boleh bisa dijalankan.
        let jobs = transfer::for_mobile(queue.snapshot()).jobs;
        let hidden = |r: &StartRequest| {
            !jobs
                .iter()
                .any(|j| j.id == r.id && j.routes.iter().any(|route| route.output == r.target))
        };
        if requests.iter().any(hidden) {
            desktop_only()?;
        }
    }
    queue.start(requests.into_iter().map(|r| (r.id, r.target, r.options)))
}

#[tauri::command]
fn pack_jobs(queue: State<'_, Queue>, ids: Vec<u64>, target: Format) -> Result<(), ConvertError> {
    queue.pack(&ids, target)
}

#[tauri::command]
fn cancel_jobs(queue: State<'_, Queue>, ids: Vec<u64>) {
    queue.cancel(&ids);
}

#[tauri::command]
fn remove_jobs(app: AppHandle, ids: Vec<u64>) -> Result<(), ConvertError> {
    app.state::<Queue>().remove(&ids);
    #[cfg(mobile)]
    mobile::discard_if_empty(&app)?;
    Ok(())
}

#[tauri::command]
fn reveal_output(queue: State<'_, Queue>, id: u64) -> Result<(), ConvertError> {
    reveal(queue.output(id))
}

#[tauri::command]
fn reveal_history(store: Storage, id: i64) -> Result<(), ConvertError> {
    reveal(store.history_output(id)?)
}

fn reveal(output: Option<PathBuf>) -> Result<(), ConvertError> {
    match output {
        Some(path) if path.exists() => {
            tauri_plugin_opener::reveal_item_in_dir(path).map_err(internal)
        }
        _ => Err(ConvertError::new(
            ErrorCode::NotFound,
            match lang() {
                Lang::Id => "file hasil sudah dipindah atau dihapus",
                Lang::En => "the output file was moved or deleted",
            },
        )),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // PDF dibaca di proses anak: program ini sendiri, yang berhenti di sini sebelum jendela dibuat.
    convertergue_core::enable_pdf_worker();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Database rusak atau disk penuh tidak boleh membuat app gagal dibuka.
            // `dirs` tidak mengenal folder data app Android, jadi di HP path-nya dari Tauri.
            #[cfg(mobile)]
            let opened = Store::open(&app.path().app_data_dir()?.join("convertergue.db"));
            #[cfg(desktop)]
            let opened = Store::open_default();
            let (store, error) = match opened {
                Ok(store) => (store, None),
                Err(e) => (Store::in_memory()?, Some(e.message)),
            };
            let store = Arc::new(store);
            set_lang(store.settings()?.lang);
            app.manage(StorageError(error));
            app.manage(store.clone());
            // Mengirim seluruh daftar untuk setiap perubahan membuat UI macet di daftar panjang.
            // Perubahan yang datang berdekatan digabung; yang terakhir selalu terkirim.
            let (changed, changes) = sync_channel(1);
            let queue = Queue::new(store.clone(), move |_| {
                // Penuh berarti pengiriman sudah dijadwalkan.
                let _ = changed.try_send(());
            });
            app.manage(queue.clone());
            #[cfg(mobile)]
            {
                app.handle().plugin(tauri_plugin_fs::init())?;
                mobile::reset(app.handle())?;
            }
            let (handle, source) = (app.handle().clone(), queue.clone());
            std::thread::spawn(move || {
                for () in changes {
                    // Gagal hanya kalau jendela sudah ditutup; tidak ada yang perlu diberi tahu.
                    let _ = handle.emit("snapshot", visible(source.snapshot()));
                    std::thread::sleep(SNAPSHOT_INTERVAL);
                }
            });
            // Memeriksa FFmpeg butuh menjalankannya, jangan memperlambat jendela terbuka.
            // Kalau gagal, alasannya ditampilkan di Pengaturan.
            std::thread::spawn(move || {
                if let Ok(Some(engine)) = store.media_engine() {
                    queue.set_media(Some(Arc::new(engine)));
                }
            });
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
            save_settings,
            pick_background,
            remove_background,
            presets,
            save_preset,
            delete_preset,
            history,
            clear_history,
            reveal_history,
            pack_jobs,
            media_status,
            use_found_media,
            pick_media,
            open_ffmpeg_site,
            remove_media,
            snapshot,
            pick_files,
            save_output,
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
