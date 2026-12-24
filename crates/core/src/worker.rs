//! Membaca PDF di proses anak (ADR 0006). PDF yang dirancang jahat bisa memakai memori tanpa batas atau berputar
//! selamanya di dalam parser; proses terpisah bisa dibatasi dan dimatikan, sedangkan thread tidak.
//!
//! Anaknya adalah program itu sendiri dengan argumen tersembunyi. Program yang tidak memanggil
//! [`enable_pdf_worker`] (tes) dan Android mengerjakannya di proses yang sama.

use std::{
    alloc::System,
    ffi::{OsStr, OsString},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        OnceLock,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

use cap::Cap;
use serde::{Deserialize, Serialize};

use crate::{CancelToken, ConvertError, ErrorCode, Format, Lang, lang, lang::tr, pdf, set_lang};

/// Tanpa batas, kecuali di proses anak.
#[global_allocator]
static MEMORY: Cap<System> = Cap::new(System, usize::MAX);

const ARG: &str = "__pdf-worker";
const MEMORY_LIMIT: usize = 2 << 30;
/// Waktu terlama tanpa kemajuan sebelum proses anak dianggap macet.
const STALL: Duration = Duration::from_secs(120);

static PROGRAM: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Dipanggil paling awal di `main`. Di proses anak, fungsi ini tidak pernah kembali.
pub fn enable_pdf_worker() {
    if std::env::args_os().nth(1).as_deref() == Some(OsStr::new(ARG)) {
        std::process::exit(serve());
    }
    if !cfg!(any(target_os = "android", target_os = "ios")) {
        let _ = PROGRAM.set(std::env::current_exe().map_err(|e| e.to_string()));
    }
}

#[derive(Serialize, Deserialize)]
struct Job {
    // `OsString` supaya nama yang bukan UTF-8 tetap bisa dikirim.
    input: OsString,
    lang: Lang,
    task: Task,
}

#[derive(Serialize, Deserialize)]
enum Task {
    Images {
        to: Format,
        dpi: Option<u32>,
        quality: Option<u8>,
        dir: OsString,
        stem: String,
    },
    Text,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Done {
    bytes: u64,
    text: String,
    warnings: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum Message {
    /// Satu halaman selesai, walau persennya belum naik.
    Alive,
    Progress(u8),
    Done(Done),
    Failed(ConvertError),
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn to_images(
    input: &Path,
    to: Format,
    dpi: Option<u32>,
    quality: Option<u8>,
    dir: &Path,
    stem: &str,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<u64, ConvertError> {
    let Some(program) = program()? else {
        return pdf::to_images(input, to, dpi, quality, dir, stem, cancel, warnings);
    };
    let task = Task::Images {
        to,
        dpi,
        quality,
        dir: dir.into(),
        stem: stem.to_owned(),
    };
    let done = delegate(program, input, task, cancel)?;
    warnings.extend(done.warnings);
    Ok(done.bytes)
}

pub(crate) fn to_text(
    input: &Path,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<String, ConvertError> {
    let Some(program) = program()? else {
        return pdf::to_text(input, cancel, warnings);
    };
    let done = delegate(program, input, Task::Text, cancel)?;
    warnings.extend(done.warnings);
    Ok(done.text)
}

fn program() -> Result<Option<&'static Path>, ConvertError> {
    match PROGRAM.get() {
        None => Ok(None),
        Some(Ok(path)) => Ok(Some(path)),
        Some(Err(e)) => Err(ConvertError::new(ErrorCode::InternalError, e.clone())),
    }
}

fn delegate(
    program: &Path,
    input: &Path,
    task: Task,
    cancel: &CancelToken,
) -> Result<Done, ConvertError> {
    let mut command = Command::new(program);
    command.arg(ARG);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let job = Job {
        input: input.into(),
        lang: lang(),
        task,
    };
    supervise(command, &job, cancel, STALL)
}

/// Proses anak selalu dimatikan dan ditunggu, lewat jalan keluar mana pun.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn supervise(
    mut command: Command,
    job: &Job,
    cancel: &CancelToken,
    stall: Duration,
) -> Result<Done, ConvertError> {
    let internal =
        |e: serde_json::Error| ConvertError::new(ErrorCode::InternalError, e.to_string());
    let mut line = serde_json::to_string(job).map_err(internal)?;
    line.push('\n');

    let mut child = Running(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Pesan "memory allocation failed" diganti error kita sendiri.
            .stderr(Stdio::null())
            .spawn()
            // Bukan `NotFound`: yang hilang programnya, bukan file masukan.
            .map_err(|e| {
                ConvertError::new(
                    ErrorCode::InternalError,
                    tr!(
                        "proses pembaca PDF tidak bisa dijalankan: {e}",
                        "the PDF reader process could not be started: {e}"
                    ),
                )
            })?,
    );
    // Dibiarkan terbuka: kalau proses ini mati, anaknya melihat stdin tertutup dan ikut berhenti.
    let mut input = child.0.stdin.take();
    if let Some(input) = &mut input {
        // Gagal menulis berarti anaknya sudah berhenti; itu dilaporkan di bawah.
        let _ = input.write_all(line.as_bytes());
    }
    let output = child.0.stdout.take();
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        for line in output.into_iter().flat_map(|o| BufReader::new(o).lines()) {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });

    let mut last = Instant::now();
    loop {
        cancel.check()?;
        match receive.recv_timeout(Duration::from_millis(100)) {
            // Baris yang tidak utuh berarti anaknya mati di tengah menulis.
            Ok(line) => match serde_json::from_str(&line) {
                Ok(Message::Alive) => last = Instant::now(),
                Ok(Message::Progress(percent)) => {
                    last = Instant::now();
                    cancel.report(f64::from(percent) / 100.0);
                }
                Ok(Message::Done(done)) => return Ok(done),
                Ok(Message::Failed(error)) => return Err(error),
                Err(_) => break,
            },
            Err(RecvTimeoutError::Timeout) if last.elapsed() < stall => {}
            Err(RecvTimeoutError::Timeout) => {
                return Err(ConvertError::new(
                    ErrorCode::LimitExceeded,
                    tr!(
                        "PDF ini terlalu lama diproses, jadi dihentikan",
                        "this PDF took too long to process and was stopped"
                    ),
                ));
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Err(stopped(child.0.wait()?))
}

/// Anaknya berhenti tanpa hasil. Keluar dengan kode 0 atau 1 berarti salah kita, bukan PDF-nya;
/// selain itu kehabisan memori, stack habis, atau crash.
fn stopped(status: ExitStatus) -> ConvertError {
    if matches!(status.code(), Some(0 | 1)) {
        return ConvertError::new(
            ErrorCode::InternalError,
            tr!(
                "proses pembaca PDF berhenti tanpa hasil",
                "the PDF reader process stopped without a result"
            ),
        );
    }
    ConvertError::new(
        ErrorCode::LimitExceeded,
        tr!(
            "PDF ini terlalu berat atau rusak: prosesnya berhenti, biasanya karena kehabisan memori",
            "this PDF is too heavy or damaged: processing stopped, usually because it ran out of memory"
        ),
    )
}

/// Isi proses anak: satu pekerjaan dari stdin, hasilnya ke stdout.
fn serve() -> i32 {
    if MEMORY.set_limit(MEMORY_LIMIT).is_err() {
        return 1;
    }
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return 1;
    }
    let Ok(job) = serde_json::from_str::<Job>(&line) else {
        return 1;
    };
    thread::spawn(|| {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        std::process::exit(1);
    });
    set_lang(job.lang);

    let cancel = CancelToken::with_progress(|p| {
        send(&Message::Progress(p));
    });
    // Persen hanya naik tiap beberapa halaman; induknya perlu tahu tiap halaman yang selesai.
    let watched = cancel.clone();
    thread::spawn(move || {
        let mut seen = 0;
        loop {
            thread::sleep(Duration::from_secs(1));
            let steps = watched.steps();
            if steps != seen {
                seen = steps;
                send(&Message::Alive);
            }
        }
    });
    let mut done = Done::default();
    let result = match job.task {
        Task::Images {
            to,
            dpi,
            quality,
            dir,
            stem,
        } => pdf::to_images(
            Path::new(&job.input),
            to,
            dpi,
            quality,
            Path::new(&dir),
            &stem,
            &cancel,
            &mut done.warnings,
        )
        .map(|bytes| done.bytes = bytes),
        Task::Text => pdf::to_text(Path::new(&job.input), &cancel, &mut done.warnings)
            .map(|text| done.text = text),
    };
    let message = match result {
        Ok(()) => Message::Done(done),
        Err(error) => Message::Failed(error),
    };
    if send(&message) { 0 } else { 1 }
}

fn send(message: &Message) -> bool {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, message).is_ok()
        && out.write_all(b"\n").is_ok()
        && out.flush().is_ok()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn job() -> Job {
        Job {
            input: "a.pdf".into(),
            lang: Lang::Id,
            task: Task::Text,
        }
    }

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_stuck_or_dead_worker_is_reported_and_cancel_stops_it() {
        let started = Instant::now();
        let token = CancelToken::default();
        let short = Duration::from_millis(300);
        let error = supervise(shell("exec sleep 30"), &job(), &token, short).unwrap_err();
        assert_eq!(error.code, ErrorCode::LimitExceeded);

        let error = supervise(shell("kill -ABRT $$"), &job(), &token, STALL).unwrap_err();
        assert_eq!(error.code, ErrorCode::LimitExceeded);

        let error = supervise(shell("echo '{\"Done'; exit 1"), &job(), &token, STALL).unwrap_err();
        assert_eq!(error.code, ErrorCode::InternalError);

        token.cancel();
        let error = supervise(shell("exec sleep 30"), &job(), &token, STALL).unwrap_err();
        assert_eq!(error.code, ErrorCode::Cancelled);
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
