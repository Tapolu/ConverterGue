use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::{Local, NaiveDateTime, TimeZone};
use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
use zip::{ZipArchive, ZipWriter, result::ZipError, write::SimpleFileOptions};

use crate::{CancelToken, ConvertError, ErrorCode, Format, lang::tr};

const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 100;
/// Batas nama panjang dan metadata lain di antara dua entri TAR.
const MAX_TAR_METADATA: u64 = 16 << 20;

/// Batas isi setelah dibuka: 200x ukuran arsip, minimal 1 GB, maksimal 50 GB.
fn expanded_limit(archive_bytes: u64) -> u64 {
    archive_bytes.saturating_mul(200).clamp(1 << 30, 50 << 30)
}

fn structure(message: String) -> ConvertError {
    ConvertError::new(ErrorCode::UnsupportedStructure, message)
}

fn too_many() -> ConvertError {
    ConvertError::new(
        ErrorCode::LimitExceeded,
        tr!(
            "terlalu banyak file (maksimum {MAX_ENTRIES})",
            "too many files (maximum {MAX_ENTRIES})"
        ),
    )
}

/// Error baca yang tidak jelas berasal dari disk dianggap arsipnya rusak.
fn read_error(e: io::Error) -> ConvertError {
    let e = ConvertError::from(e);
    match e.code {
        ErrorCode::InternalError => ConvertError::new(
            ErrorCode::CorruptInput,
            tr!("arsip rusak: {}", "damaged archive: {}", e.message),
        ),
        _ => e,
    }
}

fn zip_error(e: ZipError) -> ConvertError {
    match e {
        ZipError::Io(e) => read_error(e),
        ZipError::UnsupportedArchive(m) => structure(tr!(
            "ZIP ini belum didukung: {m}",
            "this ZIP is not supported: {m}"
        )),
        e => ConvertError::new(
            ErrorCode::CorruptInput,
            tr!("arsip rusak: {e}", "damaged archive: {e}"),
        ),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Dir,
    /// Symlink, hardlink, atau device: tidak pernah dibuat.
    Special,
}

struct Entry {
    name: String,
    kind: Kind,
    /// Hanya Unix yang punya izin eksekusi.
    #[cfg_attr(not(unix), allow(dead_code))]
    executable: bool,
    modified: Option<SystemTime>,
}

/// Nama yang di Windows tidak ditulis apa adanya: "a:b" masuk ke alternate data stream, "NUL" dan
/// kawan-kawan adalah perangkat (isinya hilang), dan titik atau spasi di akhir dibuang.
fn windows_would_change(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or(part)
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
    };
    part.contains(':')
        || part.ends_with(['.', ' '])
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || numbered("COM")
        || numbered("LPT")
}

/// Mengubah nama di arsip jadi path relatif yang pasti berada di dalam folder tujuan.
fn safe_path(name: &str) -> Result<PathBuf, ConvertError> {
    let bad = || {
        let shown: String = name.chars().take(80).collect();
        structure(tr!(
            "arsip ditolak, path di dalamnya tidak aman: {shown:?}",
            "archive rejected, it contains an unsafe path: {shown:?}"
        ))
    };
    let bytes = name.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if drive || name.starts_with(['/', '\\']) || name.contains('\0') {
        return Err(bad());
    }
    let mut path = PathBuf::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return Err(bad()),
            part if cfg!(windows) && windows_would_change(part) => return Err(bad()),
            part => path.push(part),
        }
    }
    if path.components().count() > MAX_DEPTH {
        return Err(bad());
    }
    Ok(path)
}

type Visit<'a> = dyn FnMut(&Entry, &mut dyn Read) -> Result<(), ConvertError> + 'a;

/// Reader dengan jatah yang bisa diisi ulang dari luar.
struct Metered<'a, R> {
    inner: R,
    left: &'a Cell<u64>,
}

impl<R: Read> Read for Metered<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buffer)?;
        let left = self.left.get().checked_sub(n as u64);
        self.left.set(left.ok_or_else(|| {
            io::Error::other(tr!(
                "metadata TAR terlalu besar",
                "TAR metadata is too large"
            ))
        })?);
        Ok(n)
    }
}

fn each_tar(reader: impl Read, visit: &mut Visit) -> Result<(), ConvertError> {
    let left = Cell::new(MAX_TAR_METADATA);
    let mut archive = tar::Archive::new(Metered {
        inner: reader,
        left: &left,
    });
    let mut entries = archive.entries().map_err(read_error)?;
    for n in 0.. {
        // Crate `tar` memuat nama panjang ke memori tanpa batas, jadi dibatasi di sini.
        left.set(MAX_TAR_METADATA);
        let Some(entry) = entries.next() else { break };
        if n >= MAX_ENTRIES {
            return Err(too_many());
        }
        let mut entry = entry.map_err(read_error)?;
        left.set(u64::MAX);
        let kind = match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::GNUSparse => {
                Kind::File
            }
            tar::EntryType::Directory => Kind::Dir,
            tar::EntryType::XGlobalHeader => continue,
            _ => Kind::Special,
        };
        let name = String::from_utf8(entry.path_bytes().into_owned()).map_err(|_| {
            structure(tr!(
                "nama file di arsip bukan UTF-8",
                "a file name in the archive is not UTF-8"
            ))
        })?;
        let meta = Entry {
            name,
            kind,
            executable: entry.header().mode().is_ok_and(|m| m & 0o111 != 0),
            modified: entry
                .header()
                .mtime()
                .ok()
                .and_then(|t| UNIX_EPOCH.checked_add(Duration::from_secs(t))),
        };
        visit(&meta, &mut entry)?;
    }
    left.set(u64::MAX);
    // Baca sampai habis supaya checksum GZIP ikut diperiksa.
    io::copy(&mut archive.into_inner().take(1 << 30), &mut io::sink()).map_err(read_error)?;
    Ok(())
}

fn each_zip(reader: impl Read + Seek, visit: &mut Visit) -> Result<(), ConvertError> {
    let mut archive = ZipArchive::new(reader).map_err(zip_error)?;
    if archive.len() > MAX_ENTRIES {
        return Err(too_many());
    }
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(zip_error)?;
        let kind = if entry.is_symlink() {
            Kind::Special
        } else if entry.is_dir() {
            Kind::Dir
        } else {
            Kind::File
        };
        let meta = Entry {
            name: entry.name().map_err(zip_error)?.into_owned(),
            kind,
            executable: entry.unix_mode().is_some_and(|m| m & 0o111 != 0),
            modified: entry
                .last_modified()
                .and_then(|t| NaiveDateTime::try_from(t).ok())
                .and_then(|t| Local.from_local_datetime(&t).earliest())
                .map(SystemTime::from),
        };
        visit(&meta, &mut entry)?;
    }
    Ok(())
}

fn each_entry(
    path: &Path,
    format: Format,
    cancel: &CancelToken,
    visit: &mut Visit,
) -> Result<(), ConvertError> {
    let reader = BufReader::new(cancel.guard(File::open(path)?));
    match format {
        Format::Zip => each_zip(reader, visit),
        Format::Tar => each_tar(reader, visit),
        _ => each_tar(MultiGzDecoder::new(reader), visit),
    }
}

/// Menyalin sambil mengurangi kuota; gagal begitu isinya melebihi batas.
fn copy_limited(
    from: &mut dyn Read,
    to: &mut impl Write,
    left: &mut u64,
) -> Result<(), ConvertError> {
    let mut buffer = vec![0; 64 << 10];
    loop {
        let n = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(read_error(e)),
        };
        *left = left.checked_sub(n as u64).ok_or_else(|| {
            ConvertError::new(
                ErrorCode::LimitExceeded,
                tr!(
                    "isi arsip terlalu besar dibanding ukurannya",
                    "the archive expands to far more than its size"
                ),
            )
        })?;
        to.write_all(&buffer[..n])?;
    }
}

/// Mengekstrak ke `root`, folder kosong milik kita sendiri. Mengembalikan total byte.
pub(crate) fn extract(
    input: &Path,
    format: Format,
    input_bytes: u64,
    root: &Path,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<u64, ConvertError> {
    let limit = expanded_limit(input_bytes);
    let (mut left, mut skipped, mut mac_metadata) = (limit, 0, false);
    each_entry(input, format, cancel, &mut |entry, content| {
        let relative = safe_path(&entry.name)?;
        // Finder menaruh atribut file Mac di folder ini; Finder sendiri juga tidak menampilkannya.
        if relative.starts_with("__MACOSX") {
            mac_metadata = true;
            return Ok(());
        }
        let clash = |e: io::Error| match e.kind() {
            io::ErrorKind::AlreadyExists | io::ErrorKind::NotADirectory => structure(tr!(
                "arsip berisi nama yang bentrok: {}",
                "the archive contains clashing names: {}",
                relative.display()
            )),
            _ => e.into(),
        };
        let path = root.join(&relative);
        match entry.kind {
            Kind::Special => skipped += 1,
            Kind::Dir => fs::create_dir_all(&path).map_err(clash)?,
            Kind::File => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(clash)?;
                }
                let file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(clash)?;
                let mut out = cancel.guard(&file);
                copy_limited(content, &mut out, &mut left)?;
                #[cfg(unix)]
                if entry.executable {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = file.metadata()?.permissions();
                    perms.set_mode(perms.mode() | (perms.mode() & 0o444) >> 2);
                    file.set_permissions(perms)?;
                }
                if let Some(t) = entry.modified {
                    // Tanggal hanya pelengkap; sebagian filesystem menolaknya.
                    let _ = file.set_modified(t);
                }
            }
        }
        Ok(())
    })?;
    if skipped > 0 {
        warnings.push(tr!(
            "{skipped} link atau file khusus di dalam arsip dilewati",
            "{skipped} links or special files in the archive were skipped"
        ));
    }
    if mac_metadata {
        warnings.push(tr!(
            "metadata macOS (__MACOSX) dilewati",
            "macOS metadata (__MACOSX) was skipped"
        ));
    }
    Ok(limit - left)
}

pub(crate) fn gunzip(
    input: &Path,
    input_bytes: u64,
    out: &mut File,
    cancel: &CancelToken,
) -> Result<(), ConvertError> {
    let reader = BufReader::new(cancel.guard(File::open(input)?));
    copy_limited(
        &mut MultiGzDecoder::new(reader),
        &mut cancel.guard(out),
        &mut expanded_limit(input_bytes),
    )
}

struct Source {
    path: PathBuf,
    name: String,
    dir: bool,
}

fn utf8_name(path: &Path) -> Result<String, ConvertError> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            structure(tr!(
                "nama file bukan UTF-8: {}",
                "file name is not UTF-8: {}",
                path.display()
            ))
        })
}

/// Mendaftar semua yang akan dipaketkan. Symlink di dalam folder tidak diikuti.
fn collect(inputs: &[PathBuf], warnings: &mut Vec<String>) -> Result<Vec<Source>, ConvertError> {
    let mut found: Vec<Source> = Vec::new();
    let mut skipped = 0;
    for input in inputs {
        // Supaya "." dan ".." punya nama.
        let path = if input.file_name().is_none() {
            input.canonicalize()?
        } else {
            input.clone()
        };
        let original = utf8_name(&path)?;
        let mut name = original.clone();
        let mut n = 1;
        while found.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
            name = numbered(&original, n);
            n += 1;
        }
        if name != original {
            warnings.push(tr!(
                "{original} disimpan sebagai {name} karena namanya sama",
                "{original} is stored as {name} because the name is taken"
            ));
        }
        let mut stack = vec![(path, name, 0)];
        while let Some((path, name, depth)) = stack.pop() {
            let meta = if depth == 0 {
                fs::metadata(&path)?
            } else {
                fs::symlink_metadata(&path)?
            };
            if found.len() >= MAX_ENTRIES {
                return Err(too_many());
            }
            if meta.is_dir() {
                if depth >= MAX_DEPTH {
                    return Err(structure(tr!(
                        "folder terlalu dalam",
                        "folders are nested too deeply"
                    )));
                }
                let mut children = fs::read_dir(&path)?
                    .map(|c| {
                        let child = c?.path();
                        let name = format!("{name}/{}", utf8_name(&child)?);
                        Ok((child, name, depth + 1))
                    })
                    .collect::<Result<Vec<_>, ConvertError>>()?;
                children.sort_by(|a, b| b.1.cmp(&a.1));
                stack.extend(children);
            } else if !meta.is_file() {
                skipped += 1;
                continue;
            }
            found.push(Source {
                path,
                name,
                dir: meta.is_dir(),
            });
        }
    }
    if skipped > 0 {
        warnings.push(tr!(
            "{skipped} symlink atau file khusus dilewati",
            "{skipped} symlinks or special files were skipped"
        ));
    }
    Ok(found)
}

/// "foto.jpg" jadi "foto (1).jpg".
pub(crate) fn numbered(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 => format!("{} ({n}){}", &name[..dot], &name[dot..]),
        _ => format!("{name} ({n})"),
    }
}

fn changed(source: &Source) -> ConvertError {
    ConvertError::new(
        ErrorCode::CorruptInput,
        tr!(
            "file berubah saat dibaca: {}",
            "the file changed while being read: {}",
            source.name
        ),
    )
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_: &fs::Metadata) -> bool {
    false
}

/// Folder tidak dibuka: Windows menolak `File::open` pada folder.
fn open_source(source: &Source) -> io::Result<(Option<File>, fs::Metadata)> {
    if source.dir {
        return Ok((None, fs::metadata(&source.path)?));
    }
    let file = File::open(&source.path)?;
    let meta = file.metadata()?;
    Ok((Some(file), meta))
}

fn write_tar<W: Write>(out: W, sources: &[Source]) -> Result<W, ConvertError> {
    let mut builder = tar::Builder::new(out);
    for source in sources {
        let (file, meta) = open_source(source)?;
        let size = if source.dir { 0 } else { meta.len() };
        // Header dibuat sendiri supaya nama dan ID user tidak ikut tersimpan.
        let mut header = tar::Header::new_gnu();
        header.set_size(size);
        header.set_mode(if source.dir || is_executable(&meta) {
            0o755
        } else {
            0o644
        });
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        header.set_mtime(mtime.map_or(0, |d| d.as_secs()));
        if let Some(file) = file {
            let mut content = file.take(size);
            builder.append_data(&mut header, &source.name, &mut content)?;
            if content.limit() != 0 {
                return Err(changed(source));
            }
        } else {
            header.set_entry_type(tar::EntryType::Directory);
            builder.append_data(&mut header, format!("{}/", source.name), io::empty())?;
        }
    }
    Ok(builder.into_inner()?)
}

fn write_zip(out: impl Write + Seek, sources: &[Source]) -> Result<(), ConvertError> {
    let error = |e: ZipError| match e {
        ZipError::Io(e) => e.into(),
        e => ConvertError::new(ErrorCode::InternalError, e.to_string()),
    };
    let mut writer = ZipWriter::new(out);
    for source in sources {
        let (file, meta) = open_source(source)?;
        let modified = meta
            .modified()
            .ok()
            .map(|t| chrono::DateTime::<Local>::from(t).naive_local())
            .and_then(|t| zip::DateTime::try_from(t).ok())
            .unwrap_or_default();
        let options = SimpleFileOptions::default()
            .last_modified_time(modified)
            .unix_permissions(if is_executable(&meta) { 0o755 } else { 0o644 })
            .large_file(meta.len() >= u64::from(u32::MAX));
        if let Some(mut file) = file {
            writer
                .start_file(source.name.as_str(), options)
                .map_err(error)?;
            io::copy(&mut file, &mut writer)?;
        } else {
            writer
                .add_directory(source.name.as_str(), options)
                .map_err(error)?;
        }
    }
    writer.finish().map_err(error)?.flush()?;
    Ok(())
}

/// Memaketkan file dan folder. Mengembalikan jumlah entri untuk dicocokkan oleh `verify`.
pub(crate) fn pack(
    inputs: &[PathBuf],
    format: Format,
    out: &mut File,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<(usize, u64), ConvertError> {
    let sources = collect(inputs, warnings)?;
    let out = BufWriter::new(cancel.guard(out));
    match format {
        Format::Zip => write_zip(out, &sources)?,
        Format::Tar => write_tar(out, &sources)?.flush()?,
        Format::TarGz => write_tar(GzEncoder::new(out, Compression::default()), &sources)?
            .finish()?
            .flush()?,
        _ => {
            return Err(ConvertError::new(
                ErrorCode::UnsupportedFormat,
                tr!(
                    "arsip hanya bisa zip, tar, atau tar.gz",
                    "archives can only be zip, tar, or tar.gz"
                ),
            ));
        }
    }
    let mut bytes = 0;
    for source in sources.iter().filter(|s| !s.dir) {
        bytes += fs::metadata(&source.path)?.len();
    }
    Ok((sources.len(), bytes))
}

/// Membaca ulang seluruh arsip, termasuk checksum tiap file.
pub(crate) fn verify(
    path: &Path,
    format: Format,
    expected: usize,
    cancel: &CancelToken,
) -> Result<(), ConvertError> {
    let mut count = 0;
    let invalid = |m| ConvertError::new(ErrorCode::OutputInvalid, m);
    each_entry(path, format, cancel, &mut |entry, content| {
        safe_path(&entry.name)?;
        io::copy(content, &mut io::sink()).map_err(read_error)?;
        count += 1;
        Ok(())
    })
    .map_err(|e| invalid(e.message))?;
    if count != expected {
        return Err(invalid(tr!(
            "isi arsip tidak lengkap: {count} dari {expected}",
            "the archive is incomplete: {count} of {expected}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expansion_is_bounded() {
        assert_eq!(expanded_limit(1000), 1 << 30);
        assert_eq!(expanded_limit(100 << 20), 20_000 << 20);
        assert_eq!(expanded_limit(u64::MAX), 50 << 30);

        // Isi tanpa akhir harus berhenti di batas, berapa pun ukuran arsipnya.
        let mut written = Vec::new();
        let error = copy_limited(&mut io::repeat(0), &mut written, &mut 1_000_000).unwrap_err();
        assert_eq!(error.code, ErrorCode::LimitExceeded);
        assert!(written.len() <= 1_000_000);
    }
}

#[cfg(test)]
mod windows_name_tests {
    #[test]
    fn device_and_rewritten_names_are_caught() {
        for bad in ["NUL", "con.txt", "Com1.log", "a:b", "akhir.", "akhir "] {
            assert!(super::windows_would_change(bad), "{bad}");
        }
        for fine in ["konsol.txt", "com10", "nulis.md", ".env", "foto (1).jpg"] {
            assert!(!super::windows_would_change(fine), "{fine}");
        }
    }
}
