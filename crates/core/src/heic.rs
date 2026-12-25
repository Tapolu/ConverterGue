//! HEIC dibuka dengan `sips` bawaan macOS (ADR 0007). Hasil dekodenya ditulis ke folder sementara, lalu diteruskan
//! ke jalur gambar biasa, jadi opsi dan penghapusan metadata sama dengan format lain. Ukurannya diperiksa sebelum didekode.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use image::ImageReader;
use tempfile::TempDir;

use crate::{CancelToken, ConvertError, ErrorCode, Format, lang::tr};

/// Hanya lokasi sistem, bukan PATH.
const SIPS: &str = "/usr/bin/sips";
const TIMEOUT: Duration = Duration::from_secs(120);
/// Sama dengan batas gambar lain, supaya `sips` tidak sempat membongkar gambar raksasa.
const MAX_SIDE: u64 = 32_768;
const MAX_DECODED_BYTES: u64 = 1 << 30;

/// File hasil dekode; ikut terhapus bersama nilai ini.
pub(crate) struct Decoded {
    pub(crate) path: PathBuf,
    /// Data foto asal yang tidak ikut ke hasil dekode.
    pub(crate) warnings: Vec<String>,
    _dir: TempDir,
}

/// `format` hanya `Png` (tanpa rugi) atau `Jpeg`.
pub(crate) fn decode(
    input: &Path,
    format: Format,
    cancel: &CancelToken,
) -> Result<Decoded, ConvertError> {
    let dir = tempfile::tempdir()?;
    probe(input, dir.path(), cancel)?;
    write(input, format, dir, cancel)
}

struct Info {
    alpha: bool,
    /// Lebih dari 8 bit per kanal.
    deep: bool,
}

/// Untuk disematkan di PDF: JPEG supaya kecil, kecuali fotonya punya transparansi (JPEG menghitamkannya).
pub(crate) fn decode_for_pdf(input: &Path, cancel: &CancelToken) -> Result<Decoded, ConvertError> {
    let dir = tempfile::tempdir()?;
    let info = probe(input, dir.path(), cancel)?;
    let format = if info.alpha {
        Format::Png
    } else {
        Format::Jpeg
    };
    let mut decoded = write(input, format, dir, cancel)?;
    // PNG masih 16-bit dan diperingatkan saat dimuat; JPEG sudah 8-bit sebelum sempat terlihat.
    if info.deep && format == Format::Jpeg {
        decoded.warnings.push(tr!(
            "kedalaman warna turun ke 8-bit",
            "color depth reduced to 8-bit"
        ));
    }
    Ok(decoded)
}

fn damaged(name: &str) -> ConvertError {
    ConvertError::new(
        ErrorCode::CorruptInput,
        tr!(
            "HEIC tidak bisa dibuka{name}",
            "the HEIC file could not be opened{name}"
        ),
    )
}

/// Memeriksa ukuran dari header.
fn probe(input: &Path, dir: &Path, cancel: &CancelToken) -> Result<Info, ConvertError> {
    let report = dir.join("info.txt");
    let mut command = Command::new(SIPS);
    command
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .args(["-g", "hasAlpha", "-g", "bitsPerSample"])
        // Path mutlak, supaya nama yang diawali "-" tidak dibaca sebagai opsi.
        .arg(std::path::absolute(input)?);
    run(command, &report, dir, cancel)?;
    let text = std::fs::read_to_string(&report)?;
    let value = |key: &str| {
        // Dari bawah: `sips` mencetak path dulu, dan nama file bisa berisi baris yang menyerupai properti.
        text.lines()
            .rev()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(": "))
    };
    let side = |key| value(key).and_then(|v| v.parse::<u64>().ok());
    let (Some(width), Some(height)) = (side("pixelWidth"), side("pixelHeight")) else {
        return Err(damaged(""));
    };
    let bytes = width.saturating_mul(height).saturating_mul(4);
    if width.max(height) > MAX_SIDE || bytes > MAX_DECODED_BYTES {
        return Err(ConvertError::new(
            ErrorCode::LimitExceeded,
            tr!(
                "gambar terlalu besar (maksimum 32768 piksel per sisi dan 1 GB setelah dibuka)",
                "the image is too large (maximum 32768 pixels per side and 1 GB when opened)"
            ),
        ));
    }
    Ok(Info {
        alpha: value("hasAlpha") == Some("yes"),
        deep: side("bitsPerSample").is_some_and(|bits| bits > 8),
    })
}

fn write(
    input: &Path,
    format: Format,
    dir: TempDir,
    cancel: &CancelToken,
) -> Result<Decoded, ConvertError> {
    let path = dir.path().join(format!("isi.{}", format.extensions()[0]));
    let mut command = Command::new(SIPS);
    command.args(["-s", "format", format.id()]);
    if format == Format::Jpeg {
        command.args(["-s", "formatOptions", "90"]);
    }
    command
        .arg(std::path::absolute(input)?)
        .arg("--out")
        .arg(&path);
    run(
        command,
        &dir.path().join("keluaran.txt"),
        dir.path(),
        cancel,
    )
    .and_then(|()| verify(&path))
    .map_err(|e| disk_full(dir.path()).unwrap_or(e))?;
    let mut warnings = Vec::new();
    if has_more_images(input) {
        warnings.push(tr!(
            "HEIC berisi beberapa gambar; hanya foto utama yang dikonversi",
            "the HEIC file holds several images; only the main photo was converted"
        ));
    }
    Ok(Decoded {
        path,
        warnings,
        _dir: dir,
    })
}

/// `sips` bisa selesai tanpa error tetapi meninggalkan file kosong atau terpotong, jadi dibuka penuh.
fn verify(path: &Path) -> Result<(), ConvertError> {
    let mut reader = ImageReader::open(path)
        .map_err(|_| damaged(""))?
        .with_guessed_format()?;
    // Ukurannya sudah dibatasi `probe`.
    reader.no_limits();
    reader.decode().map(drop).map_err(|_| damaged(""))
}

/// Disk penuh membuat `sips` gagal dengan pesan yang sama seperti foto rusak, jadi dicoba menulis sendiri.
fn disk_full(dir: &Path) -> Option<ConvertError> {
    let written = File::create(dir.join("ruang")).and_then(|mut file| {
        file.write_all(&vec![1; 16 << 20])?;
        file.sync_all()
    });
    written
        .err()
        .map(ConvertError::from)
        .filter(|e| e.code == ErrorCode::InsufficientDisk)
}

const MAX_META_BYTES: u64 = 8 << 20;

/// HEIC bisa menyimpan beberapa foto (burst) atau rangkaian gambar, sedangkan `sips` hanya mengambil yang utama.
/// Struktur yang tidak dikenali dianggap satu gambar.
fn has_more_images(path: &Path) -> bool {
    let read = || -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut at = 0;
        let mut several = false;
        while at + 8 <= length {
            file.seek(SeekFrom::Start(at))?;
            let mut head = [0; 16];
            file.read_exact(&mut head[..8])?;
            let mut header = 8;
            let mut size = u64::from(u32::from_be_bytes([head[0], head[1], head[2], head[3]]));
            if size == 1 {
                file.read_exact(&mut head[8..])?;
                header = 16;
                size = head[8..].iter().fold(0, |n, &b| n << 8 | u64::from(b));
            } else if size == 0 {
                size = length - at;
            }
            if size < header {
                break;
            }
            match &head[4..8] {
                // Trek film di dalam HEIC: rangkaian gambar.
                b"moov" => several = true,
                b"meta" if size - header <= MAX_META_BYTES => {
                    file.seek(SeekFrom::Start(at + header))?;
                    let mut meta = Vec::new();
                    (&mut file).take(size - header).read_to_end(&mut meta)?;
                    several |= top_level_images(&meta) > 1;
                }
                _ => {}
            }
            at = at.saturating_add(size);
        }
        Ok(several)
    };
    read().unwrap_or(false)
}

fn number(bytes: &[u8], at: &mut usize, width: usize) -> Option<u32> {
    let part = bytes.get(*at..at.checked_add(width)?)?;
    *at += width;
    Some(part.iter().fold(0, |n, &b| n << 8 | u32::from(b)))
}

/// Kotak berurutan sebagai pasangan (jenis, isi).
fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = number(bytes, &mut 0, 4)? as usize;
        let found = (bytes.get(4..8)?, bytes.get(8..size)?);
        bytes = &bytes[size..];
        Some(found)
    })
}

/// Gambar yang berdiri sendiri di kotak `meta`: bukan thumbnail, peta tambahan, ubin, atau item tersembunyi.
fn top_level_images(meta: &[u8]) -> usize {
    let mut images = Vec::new();
    let mut parts = Vec::new();
    // Empat byte pertama adalah versi dan flag.
    for (kind, body) in boxes(meta.get(4..).unwrap_or_default()) {
        let version = body.first().copied().unwrap_or(0);
        if kind == b"iinf" {
            let skip = if version == 0 { 6 } else { 8 };
            for (_, entry) in boxes(body.get(skip..).unwrap_or_default()) {
                let mut at = 4;
                let width = match entry.first() {
                    Some(2) => 2,
                    Some(3) => 4,
                    _ => continue,
                };
                let hidden = entry.get(3).is_some_and(|flags| flags & 1 == 1);
                let Some(id) = number(entry, &mut at, width) else {
                    continue;
                };
                let kind = entry.get(at + 2..at + 6).unwrap_or_default();
                if !hidden
                    && matches!(
                        kind,
                        b"hvc1" | b"av01" | b"jpeg" | b"grid" | b"iden" | b"iovl"
                    )
                {
                    images.push(id);
                }
            }
        } else if kind == b"iref" {
            let width = if version == 0 { 2 } else { 4 };
            for (reference, entry) in boxes(body.get(4..).unwrap_or_default()) {
                let mut at = 0;
                let (Some(from), Some(count)) =
                    (number(entry, &mut at, width), number(entry, &mut at, 2))
                else {
                    continue;
                };
                match reference {
                    b"thmb" | b"auxl" => parts.push(from),
                    b"dimg" => {
                        parts.extend((0..count).map_while(|_| number(entry, &mut at, width)));
                    }
                    _ => {}
                }
            }
        }
    }
    let parts: std::collections::HashSet<u32> = parts.into_iter().collect();
    images.iter().filter(|id| !parts.contains(id)).count()
}

/// Menjalankan `sips` sampai selesai, dibatalkan, atau melewati batas waktu.
fn run(
    mut command: Command,
    stdout: &Path,
    dir: &Path,
    cancel: &CancelToken,
) -> Result<(), ConvertError> {
    // Ke file, bukan pipa, supaya proses tidak macet menunggu pipanya dibaca.
    let errors = dir.join("error.txt");
    command
        .stdin(Stdio::null())
        .stdout(File::create(stdout)?)
        .stderr(File::create(&errors)?);
    let mut child = command.spawn().map_err(|e| {
        ConvertError::new(
            ErrorCode::EngineMissing,
            tr!(
                "sips bawaan macOS tidak bisa dijalankan: {e}",
                "the macOS sips tool could not be started: {e}"
            ),
        )
    })?;

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let stopped = cancel.check().and_then(|()| {
            if started.elapsed() < TIMEOUT {
                return Ok(());
            }
            Err(ConvertError::new(
                ErrorCode::LimitExceeded,
                tr!(
                    "HEIC terlalu lama dibuka, jadi dihentikan",
                    "the HEIC file took too long to open and was stopped"
                ),
            ))
        });
        if let Err(error) = stopped {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        thread::sleep(Duration::from_millis(30));
    };
    if status.success() {
        return Ok(());
    }
    // Pesan `sips` memuat path sementara, jadi hanya dipakai kalau bukan soal foto.
    let mut said = Vec::new();
    File::open(&errors)?.take(2048).read_to_end(&mut said)?;
    let detail = String::from_utf8_lossy(&said)
        .lines()
        .find(|l| !l.trim().is_empty())
        .map_or_else(String::new, |line| format!(": {}", line.trim()));
    // Tanpa kode keluar berarti `sips` mati karena sinyal; itu bukan bukti fotonya rusak.
    if status.code().is_none() {
        return Err(ConvertError::new(
            ErrorCode::InternalError,
            tr!(
                "sips berhenti mendadak{detail}",
                "sips stopped unexpectedly{detail}"
            ),
        ));
    }
    Err(damaged(""))
}

#[cfg(test)]
mod tests {
    use super::top_level_images;

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }

    fn item(id: u16, kind: &[u8; 4], hidden: bool) -> Vec<u8> {
        let mut body = vec![2, 0, 0, u8::from(hidden)];
        body.extend_from_slice(&id.to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(kind);
        boxed(b"infe", &body)
    }

    fn meta(items: &[Vec<u8>], references: &[(&[u8; 4], u16, u16)]) -> Vec<u8> {
        let mut iinf = vec![0, 0, 0, 0, 0, items.len() as u8];
        iinf.extend(items.concat());
        let mut iref = vec![0; 4];
        for (kind, from, to) in references {
            let body: Vec<u8> = [*from, 1, *to]
                .iter()
                .flat_map(|n| n.to_be_bytes())
                .collect();
            iref.extend(boxed(kind, &body));
        }
        let mut meta = vec![0; 4];
        meta.extend(boxed(b"iinf", &iinf));
        meta.extend(boxed(b"iref", &iref));
        meta
    }

    #[test]
    fn counts_only_images_that_stand_alone() {
        let single = meta(
            &[
                item(1, b"grid", false),
                item(2, b"hvc1", true),
                item(3, b"hvc1", false),
                item(4, b"hvc1", false),
                item(5, b"Exif", false),
            ],
            &[(b"dimg", 1, 2), (b"thmb", 3, 1), (b"auxl", 4, 1)],
        );
        assert_eq!(top_level_images(&single), 1);
        let two = meta(&[item(1, b"hvc1", false), item(2, b"hvc1", false)], &[]);
        assert_eq!(top_level_images(&two), 2);
        assert_eq!(top_level_images(&two[..two.len() / 2]), 0);
        assert_eq!(top_level_images(&[]), 0);
    }
}
