use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    ConvertError, ErrorCode, Format, JobState, Lang, MediaEngine, Options, lang::tr,
    picture::wallpaper,
};

const SCHEMA: &str = "
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE presets (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    target TEXT NOT NULL,
    options TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE history (
    id INTEGER PRIMARY KEY,
    finished_at INTEGER NOT NULL,
    name TEXT NOT NULL,
    source TEXT,
    target TEXT NOT NULL,
    state TEXT NOT NULL,
    error TEXT,
    output TEXT,
    output_bytes INTEGER
) STRICT;
CREATE INDEX history_time ON history (finished_at);
PRAGMA user_version = 1;
";
const SCHEMA_VERSION: i64 = 1;
const HISTORY_SHOWN: u32 = 500;
const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Nama yang sudah tidak ada (dari versi lama) tidak boleh ikut mereset pengaturan lain.
fn known_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Template warna. Nilai warnanya ada di CSS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Template {
    #[default]
    Sage,
    Teal,
    Sky,
    Periwinkle,
    Lavender,
    Orchid,
    Rose,
    Coral,
    Amber,
    Slate,
}

/// Pola di latar jendela, kalau tidak memakai gambar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    Plain,
    #[default]
    Dots,
    Grid,
    Lines,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub lang: Lang,
    pub theme: Theme,
    /// Lama riwayat disimpan. 0 berarti riwayat dimatikan.
    pub history_days: u32,
    #[serde(deserialize_with = "known_or_default")]
    pub template: Template,
    #[serde(deserialize_with = "known_or_default")]
    pub pattern: Pattern,
    /// Panduan awal sudah ditutup.
    pub onboarded: bool,
    /// Kepekatan panel di atas gambar latar, dalam persen.
    pub panel_opacity: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::default(),
            theme: Theme::default(),
            history_days: 30,
            template: Template::default(),
            pattern: Pattern::default(),
            onboarded: false,
            panel_opacity: 90,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: i64,
    pub name: String,
    pub target: Format,
    pub options: Options,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: i64,
    /// Milidetik sejak 1970 (UTC).
    #[cfg_attr(test, ts(type = "number"))]
    pub finished_at: i64,
    pub name: String,
    pub from: Option<Format>,
    pub to: Format,
    pub state: JobState,
    pub error: Option<ErrorCode>,
    pub output_name: Option<String>,
    #[cfg_attr(test, ts(type = "number | null"))]
    pub output_bytes: Option<i64>,
}

/// Hasil satu pekerjaan yang akan dicatat.
pub(crate) struct Finished<'a> {
    pub name: &'a str,
    pub from: Option<Format>,
    pub to: Format,
    pub state: JobState,
    pub error: Option<ErrorCode>,
    pub output: Option<&'a Path>,
    pub output_bytes: Option<u64>,
}

/// Pengaturan, preset, dan riwayat di SQLite lokal. Isi file tidak pernah disimpan.
pub struct Store(Mutex<Connection>);

impl From<rusqlite::Error> for ConvertError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new(
            ErrorCode::InternalError,
            tr!("penyimpanan lokal gagal: {e}", "local storage failed: {e}"),
        )
    }
}

/// Enum disimpan dengan nama yang sama seperti di JSON.
fn word(value: impl Serialize) -> Option<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => Some(s),
        _ => None,
    }
}

fn unword<T: DeserializeOwned>(word: String) -> Option<T> {
    serde_json::from_value(word.into()).ok()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

impl Store {
    /// Lokasi yang sama untuk app dan CLI. `CONVERTERGUE_DATA_DIR` menggantikannya.
    pub fn default_path() -> Option<PathBuf> {
        let dir = match std::env::var_os("CONVERTERGUE_DATA_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => dirs::data_dir()?.join("id.convertergue.desktop"),
        };
        Some(dir.join("convertergue.db"))
    }

    pub fn open(path: &Path) -> Result<Self, ConvertError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::setup(Connection::open(path)?)
    }

    pub fn open_default() -> Result<Self, ConvertError> {
        let path = Self::default_path().ok_or_else(|| {
            ConvertError::new(
                ErrorCode::NotFound,
                tr!(
                    "folder data aplikasi tidak ditemukan",
                    "the application data folder was not found"
                ),
            )
        })?;
        Self::open(&path)
    }

    /// Penyimpanan sementara yang hilang saat proses selesai.
    pub fn in_memory() -> Result<Self, ConvertError> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(mut db: Connection) -> Result<Self, ConvertError> {
        // Immediate: app dan CLI bisa membuka database baru pada saat yang sama.
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => tx.execute_batch(SCHEMA)?,
            SCHEMA_VERSION => {}
            _ => {
                return Err(ConvertError::new(
                    ErrorCode::UnsupportedFormat,
                    tr!(
                        "data dibuat oleh ConverterGue versi lebih baru",
                        "the data was created by a newer version of ConverterGue"
                    ),
                ));
            }
        }
        tx.commit()?;
        Ok(Self(Mutex::new(db)))
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn settings(&self) -> Result<Settings, ConvertError> {
        let text: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| {
                r.get(0)
            })
            .optional()?;
        // Nilai yang tidak dikenal kembali ke bawaan, jangan sampai app tidak bisa dibuka.
        Ok(text
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default())
    }

    /// Menyimpan pengaturan dan langsung menghapus riwayat yang melewati batas baru.
    pub fn set_settings(&self, settings: &Settings) -> Result<(), ConvertError> {
        let text = serde_json::to_string(settings)
            .map_err(|e| ConvertError::new(ErrorCode::InternalError, e.to_string()))?;
        self.db().execute(
            "INSERT INTO settings VALUES ('app', ?1)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [text],
        )?;
        self.prune(settings.history_days)
    }

    /// Gambar latar sebagai data URL, kalau pengguna pernah memilihnya.
    pub fn background_image(&self) -> Result<Option<String>, ConvertError> {
        Ok(self
            .db()
            .query_row(
                "SELECT value FROM settings WHERE key = 'background'",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Menyimpan salinan kecil dari gambar pilihan pengguna. File aslinya hanya dibaca,
    /// jadi latar tetap ada walaupun file itu dipindah atau dihapus.
    pub fn set_background_image(&self, source: Option<&Path>) -> Result<(), ConvertError> {
        let Some(source) = source else {
            self.db()
                .execute("DELETE FROM settings WHERE key = 'background'", [])?;
            return Ok(());
        };
        let url = format!(
            "data:image/jpeg;base64,{}",
            BASE64.encode(wallpaper(source)?)
        );
        self.db().execute(
            "INSERT INTO settings VALUES ('background', ?1)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [url],
        )?;
        Ok(())
    }

    /// FFmpeg yang disetujui pengguna. Terpisah dari `Settings` karena path ini dijalankan,
    /// jadi tidak boleh bisa diubah dari WebView.
    pub fn media_path(&self) -> Result<Option<PathBuf>, ConvertError> {
        let path: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings WHERE key = 'ffmpeg'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(path.map(PathBuf::from))
    }

    pub fn set_media_path(&self, path: Option<&Path>) -> Result<(), ConvertError> {
        let db = self.db();
        match path {
            None => db.execute("DELETE FROM settings WHERE key = 'ffmpeg'", [])?,
            Some(path) => {
                let path = path.to_str().ok_or_else(|| {
                    ConvertError::new(
                        ErrorCode::InvalidOptions,
                        tr!("lokasi FFmpeg bukan UTF-8", "the FFmpeg path is not UTF-8"),
                    )
                })?;
                db.execute(
                    "INSERT INTO settings VALUES ('ffmpeg', ?1)
                     ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                    [path],
                )?
            }
        };
        Ok(())
    }

    /// Membuka FFmpeg yang disetujui, kalau ada.
    pub fn media_engine(&self) -> Result<Option<MediaEngine>, ConvertError> {
        self.media_path()?
            .map(|path| MediaEngine::open(&path))
            .transpose()
    }

    fn prune(&self, days: u32) -> Result<(), ConvertError> {
        let oldest = if days == 0 {
            i64::MAX
        } else {
            now_ms() - i64::from(days) * DAY_MS
        };
        self.db()
            .execute("DELETE FROM history WHERE finished_at < ?1", [oldest])?;
        Ok(())
    }

    pub fn presets(&self) -> Result<Vec<Preset>, ConvertError> {
        let db = self.db();
        let mut query = db.prepare(
            "SELECT id, name, target, options FROM presets ORDER BY name COLLATE NOCASE",
        )?;
        let rows = query.query_map([], |r| {
            let (id, name) = (r.get(0)?, r.get(1)?);
            let (target, options): (String, String) = (r.get(2)?, r.get(3)?);
            Ok(unword(target)
                .zip(serde_json::from_str(&options).ok())
                .map(|(target, options)| Preset {
                    id,
                    name,
                    target,
                    options,
                }))
        })?;
        Ok(rows
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?)
    }

    /// Preset dengan nama yang sama diganti.
    pub fn save_preset(
        &self,
        name: &str,
        target: Format,
        options: &Options,
    ) -> Result<(), ConvertError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err(ConvertError::new(
                ErrorCode::InvalidOptions,
                tr!(
                    "nama preset harus 1-60 karakter",
                    "the preset name must be 1-60 characters"
                ),
            ));
        }
        options.validate_for(target)?;
        let options = serde_json::to_string(options)
            .map_err(|e| ConvertError::new(ErrorCode::InternalError, e.to_string()))?;
        self.db().execute(
            "INSERT INTO presets (name, target, options, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (name) DO UPDATE SET
                target = excluded.target,
                options = excluded.options,
                updated_at = excluded.updated_at",
            params![name, word(target), options, now_ms()],
        )?;
        Ok(())
    }

    pub fn preset(&self, name: &str) -> Result<Preset, ConvertError> {
        self.presets()?
            .into_iter()
            .find(|p| p.name == name)
            .ok_or_else(|| {
                ConvertError::new(
                    ErrorCode::NotFound,
                    tr!("preset {name:?} tidak ada", "there is no preset {name:?}"),
                )
            })
    }

    pub fn delete_preset(&self, id: i64) -> Result<(), ConvertError> {
        self.db()
            .execute("DELETE FROM presets WHERE id = ?1", [id])?;
        Ok(())
    }

    pub(crate) fn record(&self, job: &Finished) -> Result<(), ConvertError> {
        let days = self.settings()?.history_days;
        if days == 0 {
            return Ok(());
        }
        self.db().execute(
            "INSERT INTO history
                (finished_at, name, source, target, state, error, output, output_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                now_ms(),
                job.name,
                job.from.and_then(word),
                word(job.to),
                word(job.state),
                job.error.and_then(word),
                job.output.map(|p| p.to_string_lossy()),
                job.output_bytes.map(|b| b as i64),
            ],
        )?;
        self.prune(days)
    }

    /// Yang terbaru lebih dulu, maksimum 500.
    pub fn history(&self) -> Result<Vec<HistoryItem>, ConvertError> {
        self.prune(self.settings()?.history_days)?;
        let db = self.db();
        let mut query = db.prepare(
            "SELECT id, finished_at, name, source, target, state, error, output, output_bytes
             FROM history ORDER BY finished_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = query.query_map([HISTORY_SHOWN], |r| {
            let (target, state): (String, String) = (r.get(4)?, r.get(5)?);
            let output: Option<String> = r.get(7)?;
            let Some((to, state)) = unword(target).zip(unword(state)) else {
                return Ok(None);
            };
            Ok(Some(HistoryItem {
                id: r.get(0)?,
                finished_at: r.get(1)?,
                name: r.get(2)?,
                from: r.get::<_, Option<String>>(3)?.and_then(unword),
                to,
                state,
                error: r.get::<_, Option<String>>(6)?.and_then(unword),
                output_name: output
                    .and_then(|o| Some(Path::new(&o).file_name()?.to_string_lossy().into_owned())),
                output_bytes: r.get(8)?,
            }))
        })?;
        Ok(rows
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?)
    }

    pub fn history_output(&self, id: i64) -> Result<Option<PathBuf>, ConvertError> {
        let path: Option<Option<String>> = self
            .db()
            .query_row("SELECT output FROM history WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(path.flatten().map(PathBuf::from))
    }

    pub fn clear_history(&self) -> Result<(), ConvertError> {
        let db = self.db();
        db.execute("DELETE FROM history", [])?;
        // Tanpa VACUUM, nama file yang dihapus masih bisa terbaca di file database.
        db.execute_batch("VACUUM")?;
        Ok(())
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn a_removed_template_keeps_the_other_settings() {
        let old = r#"{"lang":"en","historyDays":365,"template":"tomato","accent":"blue"}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.template, Template::Sage);
        assert_eq!(settings.history_days, 365);
        assert!(!settings.onboarded);
    }
}
