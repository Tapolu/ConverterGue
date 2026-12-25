//! Perintah file untuk Android. Rust yang memegang URI; WebView tetap hanya melihat id.

use std::{
    fs, io,
    path::PathBuf,
    sync::{
        Mutex, PoisonError, TryLockError,
        atomic::{AtomicU64, Ordering},
    },
};

use convertergue_core::{ConvertError, ErrorCode, Lang, Queue, lang};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_fs::{FsExt, OpenOptions};

use crate::{internal, transfer};

/// Dipegang selama file disalin, supaya salinan yang belum masuk daftar tidak ikut dibuang.
static IMPORTING: Mutex<()> = Mutex::new(());

fn error(code: ErrorCode, id: &str, en: &str) -> ConvertError {
    ConvertError::new(
        code,
        match lang() {
            Lang::Id => id,
            Lang::En => en,
        },
    )
}

/// Salinan file masuk dan hasil konversi, keduanya di cache app.
fn dirs(app: &AppHandle) -> tauri::Result<[PathBuf; 2]> {
    let cache = app.path().app_cache_dir()?;
    Ok([cache.join("masuk"), cache.join("hasil")])
}

/// Mengosongkan sisa sesi sebelumnya dan mengunci folder tujuan queue.
pub fn reset(app: &AppHandle) -> Result<(), ConvertError> {
    let [inbox, outbox] = dirs(app).map_err(internal)?;
    for dir in [&inbox, &outbox] {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => fs::create_dir_all(dir)?,
        }
    }
    app.state::<Queue>().set_output_dir(Some(outbox));
    Ok(())
}

fn import(app: &AppHandle, file: FilePath) -> Result<PathBuf, ConvertError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let shown = match &file {
        FilePath::Url(url) => app.path().file_name(url.as_str()),
        FilePath::Path(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()),
    };
    let name = shown
        .as_deref()
        .and_then(transfer::safe_name)
        .ok_or_else(|| {
            error(
                ErrorCode::InternalError,
                "nama file tidak bisa dibaca atau tidak aman",
                "the file name is unreadable or unsafe",
            )
        })?;
    let mut read = OpenOptions::new();
    read.read(true);
    let source = app.fs().open(file, read)?;
    let [inbox, _] = dirs(app).map_err(internal)?;
    let dir = inbox.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    Ok(transfer::import(source, &dir, name)?)
}

/// File yang berhasil disalin tetap masuk daftar; error pertama dikembalikan.
pub fn pick_files(app: &AppHandle) -> Result<(), ConvertError> {
    let mut paths = Vec::new();
    let mut result = Ok(());
    let files = app.dialog().file().blocking_pick_files();
    let _importing = IMPORTING.lock().unwrap_or_else(PoisonError::into_inner);
    for file in files.into_iter().flatten() {
        match import(app, file) {
            Ok(path) => paths.push(path),
            Err(e) => result = result.and(Err(e)),
        }
    }
    app.state::<Queue>().add(paths);
    result
}

/// `false` kalau pengguna menutup dialog.
pub fn save_output(app: &AppHandle, id: u64) -> Result<bool, ConvertError> {
    let source = app.state::<Queue>().output(id).filter(|p| p.is_file());
    let (source, name) = source
        .and_then(|p| Some((p.clone(), p.file_name()?.to_str()?.to_owned())))
        .ok_or_else(|| {
            error(
                ErrorCode::NotFound,
                "file hasil sudah tidak ada",
                "the output file is gone",
            )
        })?;
    // Jenisnya harus cocok dengan ekstensi, kalau tidak nama kembar jadi "foto.jpg (1)".
    // Ekstensi yang tidak pasti dikenal Android dikirim sebagai jenis umum.
    let kind = match source.extension().and_then(|e| e.to_str()) {
        Some(e @ ("png" | "jpg" | "webp" | "bmp" | "json" | "csv" | "txt" | "md" | "html")) => e,
        Some(e @ ("zip" | "tar" | "gz" | "pdf")) => e,
        _ => "application/octet-stream",
    };
    let dialog = app
        .dialog()
        .file()
        .set_file_name(name)
        .add_filter("file", &[kind]);
    let Some(destination) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let mut read = OpenOptions::new();
    read.read(true);
    if app.fs().open(destination.clone(), read)?.metadata()?.len() > 0 {
        return Err(error(
            ErrorCode::OutputExists,
            "file itu sudah berisi, pilih nama lain",
            "that file is not empty, choose another name",
        ));
    }
    let mut write = OpenOptions::new();
    write.write(true);
    let target = app.fs().open(destination, write)?;
    transfer::export(&source, target).map_err(|e| {
        let e = e.to_string();
        error(
            ErrorCode::InternalError,
            &format!("gagal menyimpan, file di tujuan tidak lengkap: {e}"),
            &format!("saving failed, the destination file is incomplete: {e}"),
        )
    })?;
    Ok(true)
}

/// Salinan hanya dibuang saat daftar kosong, karena pekerjaan gabungan memakai file yang sama.
pub fn discard_if_empty(app: &AppHandle) -> Result<(), ConvertError> {
    let _idle = match IMPORTING.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        // Sisa salinannya dibuang saat daftar dikosongkan lagi atau app dibuka.
        Err(TryLockError::WouldBlock) => return Ok(()),
    };
    if app.state::<Queue>().snapshot().jobs.is_empty() {
        reset(app)?;
    }
    Ok(())
}
