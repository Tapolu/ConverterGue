use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{
    CancelToken, ConvertError, Detection, ErrorCode, Format, Options, Outcome, PackRequest,
    Request, Route, Store, convert, detect, find_route, lang::tr, pack, routes, store::Finished,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    /// Sudah dikenali dan belum diminta konversi.
    Ready,
    /// Tidak bisa dikenali, jadi tidak bisa dikonversi.
    Unsupported,
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

impl JobState {
    fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running | Self::Cancelling)
    }
}

/// Keadaan satu file seperti yang dilihat UI. Path lengkap sengaja tidak disertakan.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Job {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: u64,
    pub name: String,
    pub detection: Option<Detection>,
    pub routes: Vec<Route>,
    pub state: JobState,
    pub target: Option<Format>,
    pub error: Option<ConvertError>,
    pub output_name: Option<String>,
    #[cfg_attr(test, ts(type = "number | null"))]
    pub output_bytes: Option<u64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Selalu naik; penerima boleh membuang snapshot dengan angka lebih kecil.
    #[cfg_attr(test, ts(type = "number"))]
    pub revision: u64,
    /// `None` berarti hasil disimpan di folder file asal.
    pub output_dir: Option<String>,
    pub jobs: Vec<Job>,
}

#[derive(Clone)]
enum Source {
    One(PathBuf),
    /// Pekerjaan memaketkan beberapa sumber jadi satu arsip.
    Pack(Vec<PathBuf>),
}

struct Entry {
    job: Job,
    source: Source,
    /// Folder tujuan saat konversi diminta; perubahan setelahnya tidak berpengaruh.
    output_dir: Option<PathBuf>,
    output: Option<PathBuf>,
    options: Options,
    cancel: CancelToken,
}

#[derive(Default)]
struct State {
    revision: u64,
    next_id: u64,
    output_dir: Option<PathBuf>,
    entries: Vec<Entry>,
    working: bool,
}

impl State {
    fn entry(&mut self, id: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.job.id == id)
    }

    /// `true` sekali saja, sampai worker yang berjalan selesai.
    fn needs_worker(&mut self) -> bool {
        let pending = self.entries.iter().any(|e| e.job.state == JobState::Queued);
        pending && !std::mem::replace(&mut self.working, true)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            revision: self.revision,
            output_dir: self
                .output_dir
                .as_ref()
                .map(|d| d.to_string_lossy().into_owned()),
            jobs: self.entries.iter().map(|e| e.job.clone()).collect(),
        }
    }
}

type Notify = Box<dyn Fn(Snapshot) + Send + Sync>;

struct Inner {
    state: Mutex<State>,
    idle: Condvar,
    notify: Notify,
    store: Arc<Store>,
}

/// Antrean konversi: satu file diproses pada satu waktu, di thread terpisah.
#[derive(Clone)]
pub struct Queue(Arc<Inner>);

impl Queue {
    /// `notify` dipanggil setiap ada perubahan, bisa dari thread mana pun.
    /// Hasil tiap pekerjaan dicatat ke riwayat di `store`.
    pub fn new(store: Arc<Store>, notify: impl Fn(Snapshot) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner {
            state: Mutex::default(),
            idle: Condvar::new(),
            notify: Box::new(notify),
            store,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Mengubah state, lalu memberi tahu setelah lock dilepas.
    fn update<R>(&self, change: impl FnOnce(&mut State) -> R) -> R {
        let (result, snapshot) = {
            let mut state = self.lock();
            let result = change(&mut state);
            state.revision += 1;
            (result, state.snapshot())
        };
        (self.0.notify)(snapshot);
        result
    }

    pub fn snapshot(&self) -> Snapshot {
        self.lock().snapshot()
    }

    /// Menambah file. Path yang sudah ada di daftar dilewati.
    pub fn add(&self, paths: impl IntoIterator<Item = PathBuf>) {
        // Baca disk di luar lock supaya UI tidak tertahan.
        let found: Vec<_> = paths.into_iter().map(|p| (detect(&p), p)).collect();
        self.update(|state| {
            for (detected, path) in found {
                let listed = |e: &Entry| matches!(&e.source, Source::One(p) if *p == path);
                if !state.entries.iter().any(listed) {
                    state.next_id += 1;
                    let entry = Entry::new(state.next_id, path, detected);
                    state.entries.push(entry);
                }
            }
        });
    }

    pub fn set_output_dir(&self, dir: Option<PathBuf>) {
        self.update(|state| state.output_dir = dir);
    }

    /// Mengeluarkan file dari daftar. File yang sedang diproses tetap tinggal.
    pub fn remove(&self, ids: &[u64]) {
        self.update(|state| {
            state
                .entries
                .retain(|e| e.job.state.is_active() || !ids.contains(&e.job.id));
        });
    }

    /// Mengantrekan konversi. Permintaan yang salah dilewati tanpa mengubah status filenya,
    /// dan error pertama dikembalikan setelah yang lain masuk antrean.
    pub fn start(
        &self,
        requests: impl IntoIterator<Item = (u64, Format, Options)>,
    ) -> Result<(), ConvertError> {
        let (spawn, result) = self.update(|state| {
            let dir = state.output_dir.clone();
            let mut result = Ok(());
            for (id, target, options) in requests {
                let queued = match state.entry(id) {
                    Some(entry) => entry.enqueue(target, options, dir.clone()),
                    None => Err(ConvertError::new(
                        ErrorCode::NotFound,
                        tr!(
                            "file sudah tidak ada di daftar",
                            "the file is no longer in the list"
                        ),
                    )),
                };
                result = result.and(queued);
            }
            (state.needs_worker(), result)
        });
        self.spawn_if(spawn);
        result
    }

    /// Memaketkan file di daftar jadi satu arsip, sebagai pekerjaan baru.
    pub fn pack(&self, ids: &[u64], target: Format) -> Result<(), ConvertError> {
        find_route(Format::Folder, target)?;
        let spawn = self.update(|state| {
            let paths: Vec<_> = state
                .entries
                .iter()
                .filter(|e| ids.contains(&e.job.id))
                .filter_map(|e| match &e.source {
                    Source::One(path) => Some(path.clone()),
                    Source::Pack(_) => None,
                })
                .collect();
            if paths.is_empty() {
                return Err(ConvertError::new(
                    ErrorCode::NotFound,
                    tr!(
                        "tidak ada file untuk dipaketkan",
                        "there are no files to pack"
                    ),
                ));
            }
            state.next_id += 1;
            let output_dir = state.output_dir.clone();
            let entry = Entry::packing(state.next_id, paths, target, output_dir);
            state.entries.push(entry);
            Ok(state.needs_worker())
        })?;
        self.spawn_if(spawn);
        Ok(())
    }

    fn spawn_if(&self, spawn: bool) {
        if spawn {
            let queue = self.clone();
            std::thread::spawn(move || queue.work());
        }
    }

    /// Mengirim snapshot baru tanpa perubahan data, misalnya setelah bahasa diganti.
    pub fn refresh(&self) {
        self.update(|_| ());
    }

    pub fn cancel(&self, ids: &[u64]) {
        self.update(|state| {
            for entry in &mut state.entries {
                if ids.contains(&entry.job.id) {
                    match entry.job.state {
                        JobState::Queued => entry.job.state = JobState::Cancelled,
                        JobState::Running => {
                            entry.cancel.cancel();
                            entry.job.state = JobState::Cancelling;
                        }
                        _ => {}
                    }
                }
            }
        });
    }

    /// Lokasi hasil konversi yang sudah selesai.
    pub fn output(&self, id: u64) -> Option<PathBuf> {
        self.lock().entry(id)?.output.clone()
    }

    /// Membatalkan semuanya dan menunggu file sementara dibersihkan.
    /// Mengembalikan `false` kalau belum selesai sampai batas waktu.
    pub fn shutdown(&self, timeout: Duration) -> bool {
        let ids: Vec<_> = self.lock().entries.iter().map(|e| e.job.id).collect();
        self.cancel(&ids);
        self.wait(timeout)
    }

    /// Menunggu sampai tidak ada pekerjaan.
    pub fn wait(&self, timeout: Duration) -> bool {
        let (_guard, result) = self
            .0
            .idle
            .wait_timeout_while(self.lock(), timeout, |s| s.working)
            .unwrap_or_else(PoisonError::into_inner);
        !result.timed_out()
    }

    fn work(&self) {
        while let Some((id, work, cancel)) = self.next() {
            // Codec yang panic tidak boleh menghentikan antrean.
            let result = catch_unwind(AssertUnwindSafe(|| match &work {
                Work::Convert(request) => convert(request, &cancel),
                Work::Pack(request) => pack(request, &cancel),
            }))
            .unwrap_or_else(|_| {
                Err(ConvertError::new(
                    ErrorCode::InternalError,
                    tr!(
                        "mesin konversi berhenti tiba-tiba",
                        "the conversion engine stopped unexpectedly"
                    ),
                ))
            });
            // Dicatat sebelum status berubah, supaya riwayat sudah lengkap saat UI diberi tahu.
            let recorded = self.record(id, &result);
            self.update(|state| {
                if let Some(entry) = state.entry(id) {
                    entry.finish(result);
                    if let Err(e) = recorded {
                        entry.job.warnings.push(e.message);
                    }
                }
            });
        }
    }

    fn record(&self, id: u64, result: &Result<Outcome, ConvertError>) -> Result<(), ConvertError> {
        let Some((name, from, to)) = self.lock().entry(id).and_then(|e| {
            let from = e.job.detection.as_ref().map(|d| d.format);
            Some((e.job.name.clone(), from, e.job.target?))
        }) else {
            return Ok(());
        };
        let done = result.as_ref().ok();
        let error = result.as_ref().err().map(|e| e.code);
        self.0.store.record(&Finished {
            name: &name,
            from,
            to,
            state: state_after(result),
            error: error.filter(|c| *c != ErrorCode::Cancelled),
            output: done.map(|d| d.output.as_path()),
            output_bytes: done.map(|d| d.output_bytes),
        })
    }

    /// Mengambil pekerjaan berikutnya, atau menandai worker selesai dalam lock yang sama.
    fn next(&self) -> Option<(u64, Work, CancelToken)> {
        self.update(|state| {
            let queued = state.entries.iter_mut().find_map(|e| {
                let target = e.job.target.filter(|_| e.job.state == JobState::Queued)?;
                Some((e, target))
            });
            let Some((entry, target)) = queued else {
                state.working = false;
                self.0.idle.notify_all();
                return None;
            };
            entry.job.state = JobState::Running;
            let output_dir = entry.output_dir.clone();
            let work = match entry.source.clone() {
                Source::One(input) => Work::Convert(Request {
                    input,
                    output_dir,
                    target,
                    options: entry.options.clone(),
                    rename_on_conflict: true,
                }),
                Source::Pack(inputs) => Work::Pack(PackRequest {
                    inputs,
                    output_dir,
                    name: None,
                    target,
                    rename_on_conflict: true,
                }),
            };
            Some((entry.job.id, work, entry.cancel.clone()))
        })
    }
}

enum Work {
    Convert(Request),
    Pack(PackRequest),
}

fn state_after(result: &Result<Outcome, ConvertError>) -> JobState {
    match result {
        Ok(_) => JobState::Completed,
        Err(e) if e.code == ErrorCode::Cancelled => JobState::Cancelled,
        Err(_) => JobState::Failed,
    }
}

impl Entry {
    fn packing(id: u64, paths: Vec<PathBuf>, target: Format, output_dir: Option<PathBuf>) -> Self {
        let name = format!("{}.{}", crate::convert::pack_name(&paths), target.id());
        Self {
            job: Job {
                id,
                name,
                detection: None,
                routes: Vec::new(),
                state: JobState::Queued,
                target: Some(target),
                error: None,
                output_name: None,
                output_bytes: None,
                warnings: Vec::new(),
            },
            source: Source::Pack(paths),
            output_dir,
            output: None,
            options: Options::default(),
            cancel: CancelToken::default(),
        }
    }

    fn new(id: u64, path: PathBuf, detected: Result<Detection, ConvertError>) -> Self {
        let (detection, mut error) = match detected {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(e)),
        };
        let format = detection.as_ref().map(|d| d.format);
        let routes: Vec<_> = routes()
            .iter()
            .filter(|r| Some(r.input) == format)
            .copied()
            .collect();
        if let (Some(format), true) = (format, routes.is_empty()) {
            error = Some(ConvertError::new(
                ErrorCode::UnsupportedFormat,
                tr!(
                    "belum ada konversi dari {}",
                    "no conversion from {} yet",
                    format.id()
                ),
            ));
        }
        Self {
            job: Job {
                id,
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                detection,
                state: if routes.is_empty() {
                    JobState::Unsupported
                } else {
                    JobState::Ready
                },
                routes,
                target: None,
                error,
                output_name: None,
                output_bytes: None,
                warnings: Vec::new(),
            },
            source: Source::One(path),
            output_dir: None,
            output: None,
            options: Options::default(),
            cancel: CancelToken::default(),
        }
    }

    fn enqueue(
        &mut self,
        target: Format,
        options: Options,
        output_dir: Option<PathBuf>,
    ) -> Result<(), ConvertError> {
        if self.job.state.is_active() {
            return Ok(());
        }
        let Some(detection) = &self.job.detection else {
            return Err(ConvertError::new(
                ErrorCode::UnsupportedFormat,
                tr!("format file tidak dikenali", "file format not recognized"),
            ));
        };
        options.validate(find_route(detection.format, target)?)?;
        self.options = options;
        self.output_dir = output_dir;
        self.cancel = CancelToken::default();
        self.output = None;
        self.job.state = JobState::Queued;
        self.job.target = Some(target);
        self.job.error = None;
        self.job.output_name = None;
        self.job.output_bytes = None;
        self.job.warnings.clear();
        Ok(())
    }

    fn finish(&mut self, result: Result<Outcome, ConvertError>) {
        self.job.state = state_after(&result);
        match result {
            Ok(done) => {
                self.job.output_name = done
                    .output
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                self.job.output_bytes = Some(done.output_bytes);
                self.job.warnings = done.warnings;
                self.output = Some(done.output);
            }
            Err(e) if e.code == ErrorCode::Cancelled => {}
            Err(e) => self.job.error = Some(e),
        }
    }
}
