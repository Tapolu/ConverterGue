use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Serialize;
use tempfile::NamedTempFile;

use crate::{
    CancelToken, ConvertError, Engine, ErrorCode, Format, MediaEngine, Operation, Options, archive,
    data, detect, find_route, heic, lang::tr, media, pdf, picture, text, worker,
};

const MAX_RENAMES: u32 = 999;

#[derive(Debug, Clone)]
pub struct Request {
    pub input: PathBuf,
    /// Harus sudah ada. `None` berarti folder yang sama dengan file asal.
    pub output_dir: Option<PathBuf>,
    pub target: Format,
    pub options: Options,
    /// `true`: pakai nama lain seperti "foto (1).jpg" kalau nama hasil sudah dipakai.
    pub rename_on_conflict: bool,
    /// Hanya dipakai untuk audio dan video.
    pub media: Option<Arc<MediaEngine>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub input: PathBuf,
    pub output: PathBuf,
    pub from: Format,
    pub to: Format,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub warnings: Vec<String>,
}

/// Deteksi, konversi ke file sementara, validasi, lalu simpan tanpa menimpa apa pun.
pub fn convert(request: &Request, cancel: &CancelToken) -> Result<Outcome, ConvertError> {
    let result = run(request, cancel);
    // Saat dibatalkan, codec melaporkan error I/O biasa; samakan jadi Cancelled.
    if result.is_err() {
        cancel.check()?;
    }
    result
}

fn target_dir<'a>(input: &'a Path, chosen: Option<&'a Path>) -> Result<&'a Path, ConvertError> {
    let dir = chosen.unwrap_or_else(|| match input.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    });
    if !dir.is_dir() {
        return Err(ConvertError::new(
            ErrorCode::NotFound,
            tr!(
                "folder tujuan tidak ada: {}",
                "output folder does not exist: {}",
                dir.display()
            ),
        ));
    }
    Ok(dir)
}

fn run(request: &Request, cancel: &CancelToken) -> Result<Outcome, ConvertError> {
    let Request {
        input,
        target,
        options,
        rename_on_conflict: rename,
        ..
    } = request;
    let found = detect(input)?;
    let route = find_route(found.format, *target)?;
    options.validate(route)?;
    let ffmpeg = media::require(request.media.as_deref(), route)?;

    if route.operation == Operation::Pack {
        return pack_now(
            &PackRequest {
                inputs: vec![input.clone()],
                output_dir: request.output_dir.clone(),
                name: None,
                target: *target,
                rename_on_conflict: *rename,
            },
            cancel,
        );
    }

    let dir = target_dir(input, request.output_dir.as_deref())?;
    let stem = stem(input, found.format)?;
    let mut warnings = Vec::new();
    if !found.extension_matches {
        let format = found.format.id();
        warnings.push(tr!(
            "ekstensi file tidak sesuai, isinya {format}",
            "the extension does not match, the content is {format}"
        ));
    }
    let name = match (route.operation, target.extensions().first()) {
        (Operation::Convert, Some(ext)) => format!("{stem}.{ext}"),
        _ => stem.clone(),
    };
    let slot = Slot {
        dir,
        name: &name,
        folder: false,
        rename: *rename,
    };

    let (output, output_bytes) = match route.engine {
        Engine::NativePdf if route.operation == Operation::Pages => {
            let slot = Slot {
                folder: true,
                ..slot
            };
            slot.check()?;
            // Folder sementara hanya bisa dibuka pemiliknya; `root` di dalamnya punya izin biasa.
            let staged = tempfile::Builder::new()
                .prefix(".convertergue-")
                .tempdir_in(dir)?;
            let root = staged.path().join("isi");
            std::fs::create_dir(&root)?;
            let bytes = worker::to_images(
                input,
                *target,
                options.dpi,
                options.quality,
                &root,
                &stem,
                cancel,
                &mut warnings,
            )?;
            cancel.check()?;
            (slot.commit_dir(&root)?, bytes)
        }
        Engine::NativeArchive if found.format != Format::Gz => {
            let slot = Slot {
                folder: true,
                ..slot
            };
            slot.check()?;
            // Folder sementara hanya bisa dibuka pemiliknya; `root` di dalamnya punya izin biasa.
            let staged = tempfile::Builder::new()
                .prefix(".convertergue-")
                .tempdir_in(dir)?;
            let root = staged.path().join("isi");
            std::fs::create_dir(&root)?;
            let bytes = archive::extract(
                input,
                found.format,
                found.bytes,
                &root,
                cancel,
                &mut warnings,
            )?;
            cancel.check()?;
            // "foto.zip" yang isinya hanya folder "foto" tidak perlu jadi foto/foto.
            let nested = root.join(&stem);
            let single = std::fs::read_dir(&root)?.count() == 1 && nested.is_dir();
            let output = slot.commit_dir(if single { &nested } else { &root })?;
            (output, bytes)
        }
        engine => slot.write(cancel, |file, path| {
            match engine {
                Engine::NativeImage => {
                    warnings.extend(picture::convert(
                        input,
                        found.format,
                        *target,
                        options,
                        file,
                        cancel,
                    )?);
                    file.sync_all()?;
                    picture::verify(path, *target, cancel)?;
                }
                Engine::SystemImage if *target == Format::Pdf => {
                    let decoded = heic::decode_for_pdf(input, cancel)?;
                    let format = detect(&decoded.path)?.format;
                    let pages = [(decoded.path.clone(), format)];
                    warnings.extend(decoded.warnings.iter().cloned());
                    let bytes = pdf::from_images(&pages, cancel, &mut warnings)?;
                    pdf::save(file, bytes, 1)?;
                }
                Engine::SystemImage => {
                    let decoded = heic::decode(input, Format::Png, cancel)?;
                    warnings.extend(decoded.warnings.iter().cloned());
                    warnings.extend(picture::convert(
                        &decoded.path,
                        Format::Png,
                        *target,
                        options,
                        file,
                        cancel,
                    )?);
                    file.sync_all()?;
                    picture::verify(path, *target, cancel)?;
                }
                // Checksum GZIP sudah diperiksa saat dibaca.
                Engine::NativeArchive => {
                    archive::gunzip(input, found.bytes, file, cancel)?;
                    file.sync_all()?;
                }
                Engine::NativePdf if found.format == Format::Pdf => {
                    let text = worker::to_text(input, cancel, &mut warnings)?;
                    cancel.guard(&mut *file).write_all(text.as_bytes())?;
                    file.sync_all()?;
                }
                Engine::NativePdf if found.format.is_image() => {
                    let pages = [(input.clone(), found.format)];
                    let bytes = pdf::from_images(&pages, cancel, &mut warnings)?;
                    pdf::save(file, bytes, 1)?;
                }
                Engine::NativePdf => {
                    let text = data::read_text(input)?;
                    let markdown = found.format == Format::Md;
                    let (bytes, pages) = pdf::from_text(&text, markdown, cancel, &mut warnings)?;
                    pdf::save(file, bytes, pages)?;
                }
                Engine::Ffmpeg => {
                    if let Some(ffmpeg) = ffmpeg {
                        let (from, to) = (found.format, *target);
                        let warnings = &mut warnings;
                        media::convert(ffmpeg, input, from, to, options, path, cancel, warnings)?;
                    }
                    file.sync_all()?;
                }
                Engine::NativeData | Engine::NativeText => {
                    let text = data::read_text(input)?;
                    cancel.check()?;
                    let result = if engine == Engine::NativeData {
                        data::convert(&text, found.format, *target, options, &mut warnings)?
                    } else {
                        text::convert(&text, &stem, found.format, *target, &mut warnings)?
                    };
                    // Isinya sudah diperiksa di memori; yang di disk tinggal dicocokkan.
                    cancel.guard(&mut *file).write_all(result.as_bytes())?;
                    file.sync_all()?;
                    if std::fs::read(path)? != result.as_bytes() {
                        return Err(ConvertError::new(
                            ErrorCode::OutputInvalid,
                            tr!(
                                "hasil di disk tidak sama dengan yang ditulis",
                                "the file on disk does not match what was written"
                            ),
                        ));
                    }
                }
            }
            Ok(())
        })?,
    };

    Ok(Outcome {
        input: input.clone(),
        output,
        from: found.format,
        to: *target,
        input_bytes: found.bytes,
        output_bytes,
        warnings,
    })
}

#[derive(Debug, Clone)]
pub struct PackRequest {
    /// File dan folder yang dimasukkan ke arsip.
    pub inputs: Vec<PathBuf>,
    /// Harus sudah ada. `None` berarti folder tempat sumber pertama berada.
    pub output_dir: Option<PathBuf>,
    /// Nama arsip tanpa ekstensi. `None` berarti nama sumbernya, atau "arsip" kalau lebih dari satu.
    pub name: Option<String>,
    pub target: Format,
    pub rename_on_conflict: bool,
}

/// Memaketkan banyak file dan folder jadi satu arsip.
pub fn pack(request: &PackRequest, cancel: &CancelToken) -> Result<Outcome, ConvertError> {
    let result = pack_now(request, cancel);
    if result.is_err() {
        cancel.check()?;
    }
    result
}

/// Nama arsip bawaan, tanpa ekstensi.
pub(crate) fn pack_name(inputs: &[PathBuf]) -> String {
    match inputs {
        [one] => one
            .canonicalize()
            .ok()
            .and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| tr!("arsip", "archive")),
        _ => tr!("arsip", "archive"),
    }
}

fn pack_now(request: &PackRequest, cancel: &CancelToken) -> Result<Outcome, ConvertError> {
    let PackRequest { inputs, target, .. } = request;
    let route = find_route(Format::Folder, *target)?;
    let first = inputs.first().ok_or_else(|| {
        ConvertError::new(
            ErrorCode::InvalidOptions,
            tr!(
                "tidak ada file untuk dipaketkan",
                "there are no files to pack"
            ),
        )
    })?;
    let dir = target_dir(first, request.output_dir.as_deref())?;
    let inside = dir.canonicalize()?;
    for input in inputs {
        let source = input.canonicalize()?;
        if source.is_dir() && inside.starts_with(source) {
            return Err(ConvertError::new(
                ErrorCode::InvalidOptions,
                tr!(
                    "folder tujuan berada di dalam folder yang dipaketkan",
                    "the output folder is inside the folder being packed"
                ),
            ));
        }
    }
    let base = request.name.clone().unwrap_or_else(|| pack_name(inputs));
    if base.is_empty() || base.contains(['/', '\\', '\0']) || base.starts_with('.') {
        return Err(ConvertError::new(
            ErrorCode::InvalidOptions,
            tr!("nama arsip tidak valid", "invalid archive name"),
        ));
    }
    let slot = Slot {
        dir,
        name: &format!("{base}.{}", route.output.id()),
        folder: false,
        rename: request.rename_on_conflict,
    };
    let mut warnings = Vec::new();
    let mut input_bytes = 0;
    if route.engine == Engine::NativePdf {
        let pages = images_in(inputs, &mut warnings)?;
        // Ditolak sebelum HEIC didekode satu per satu.
        pdf::check_pages(pages.len())?;
        let (output, output_bytes) = slot.write(cancel, |file, _| {
            // HEIC dibuka dulu; file sementaranya hidup sampai PDF selesai ditulis.
            let mut decoded = Vec::new();
            let mut ready = Vec::with_capacity(pages.len());
            let mut decoded_bytes = 0;
            for (path, format) in &pages {
                input_bytes += std::fs::metadata(path)?.len();
                if *format == Format::Heic {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let named = |mut e: ConvertError| {
                        e.message = format!("{name}: {}", e.message);
                        e
                    };
                    let page = heic::decode_for_pdf(path, cancel).map_err(named)?;
                    // Berhenti sebelum file sementara memenuhi disk; `from_images` juga menolak sebanyak ini.
                    decoded_bytes += std::fs::metadata(&page.path)?.len();
                    pdf::check_size(decoded_bytes)?;
                    warnings.extend(page.warnings.iter().map(|w| format!("{name}: {w}")));
                    ready.push((page.path.clone(), detect(&page.path)?.format));
                    decoded.push(page);
                } else {
                    ready.push((path.clone(), *format));
                }
            }
            if !decoded.is_empty() {
                warnings.push(tr!(
                    "HEIC disimpan sebagai gambar biasa: HDR, gerakan Live Photo, dan metadata (tanggal, lokasi) tidak ikut",
                    "HEIC photos were stored as plain images: HDR, Live Photo motion and metadata (date, location) are not kept"
                ));
            }
            let bytes = pdf::from_images(&ready, cancel, &mut warnings)?;
            pdf::save(file, bytes, pages.len())
        })?;
        return Ok(Outcome {
            input: first.clone(),
            output,
            from: Format::Folder,
            to: *target,
            input_bytes,
            output_bytes,
            warnings,
        });
    }
    let (output, output_bytes) = slot.write(cancel, |file, path| {
        let (count, bytes) = archive::pack(inputs, *target, file, cancel, &mut warnings)?;
        input_bytes = bytes;
        file.sync_all()?;
        archive::verify(path, *target, count, cancel)
    })?;
    Ok(Outcome {
        input: first.clone(),
        output,
        from: Format::Folder,
        to: *target,
        input_bytes,
        output_bytes,
        warnings,
    })
}

/// HEIC hanya bisa jadi halaman di sistem yang punya dekodernya.
fn can_be_page(format: Format) -> bool {
    find_route(format, Format::Pdf).is_ok() && (format.is_image() || format == Format::Heic)
}

/// Gambar untuk digabung jadi PDF: file sesuai urutan pilihan, isi folder sesuai urutan nama.
fn images_in(
    inputs: &[PathBuf],
    warnings: &mut Vec<String>,
) -> Result<Vec<(PathBuf, Format)>, ConvertError> {
    let not_image = |path: &Path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        ConvertError::new(
            ErrorCode::UnsupportedFormat,
            tr!(
                "hanya gambar yang bisa digabung jadi PDF: {name}",
                "only images can be combined into a PDF: {name}"
            ),
        )
    };
    let mut images = Vec::new();
    let mut skipped = Vec::new();
    for input in inputs {
        if !input.is_dir() {
            let format = detect(input)?.format;
            if !can_be_page(format) {
                return Err(not_image(input));
            }
            images.push((input.clone(), format));
            continue;
        }
        let mut entries = std::fs::read_dir(input)?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by(|a, b| pdf::natural_order(&a.to_string_lossy(), &b.to_string_lossy()));
        for path in entries {
            let hidden = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if hidden {
                continue;
            }
            // Symlink dilewati, sama seperti saat memaketkan arsip.
            let file = path.symlink_metadata()?.is_file();
            // HEIC di sistem tanpa dekodernya diperlakukan sebagai file lain: dilewati dan disebut namanya.
            let heic: &[&str] = if cfg!(target_os = "macos") {
                &["heic", "heif"]
            } else {
                &[]
            };
            let looks_like_image = path.extension().is_some_and(|e| {
                ["png", "jpg", "jpeg", "webp", "bmp"]
                    .iter()
                    .chain(heic)
                    .any(|i| e.eq_ignore_ascii_case(i))
            });
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            match file.then(|| detect(&path)) {
                Some(Ok(found)) if can_be_page(found.format) => images.push((path, found.format)),
                // Gambar yang rusak tidak boleh hilang diam-diam dari hasil.
                Some(Err(e)) if looks_like_image => {
                    return Err(ConvertError::new(e.code, format!("{name}: {}", e.message)));
                }
                Some(Ok(_)) if looks_like_image => return Err(not_image(&path)),
                _ => skipped.push(name.into_owned()),
            }
        }
    }
    if !skipped.is_empty() {
        let count = skipped.len();
        let names = skipped[..count.min(3)].join(", ");
        warnings.push(tr!(
            "{count} isi folder dilewati (bukan gambar, subfolder, atau symlink): {names}",
            "{count} folder entries were skipped (not images, subfolders, or symlinks): {names}"
        ));
    }
    if images.is_empty() {
        return Err(ConvertError::new(
            ErrorCode::InvalidOptions,
            tr!(
                "tidak ada gambar untuk dijadikan PDF",
                "there are no images to turn into a PDF"
            ),
        ));
    }
    Ok(images)
}

/// Nama yang akan dipakai hasil. Hasil ditulis ke tempat sementara, lalu dipindah tanpa menimpa.
struct Slot<'a> {
    dir: &'a Path,
    name: &'a str,
    folder: bool,
    rename: bool,
}

impl Slot<'_> {
    fn path(&self, attempt: u32) -> PathBuf {
        self.dir.join(match (attempt, self.folder) {
            (0, _) => self.name.to_owned(),
            (n, true) => format!("{} ({n})", self.name),
            (n, false) => archive::numbered(self.name, n),
        })
    }

    fn exists(&self, path: &Path) -> ConvertError {
        ConvertError::new(
            ErrorCode::OutputExists,
            tr!(
                "tujuan sudah ada: {}",
                "the output already exists: {}",
                path.display()
            ),
        )
    }

    /// Gagal cepat; jaminan tidak menimpa tetap dari `commit`.
    fn check(&self) -> Result<(), ConvertError> {
        let path = self.path(0);
        if !self.rename && path.symlink_metadata().is_ok() {
            return Err(self.exists(&path));
        }
        Ok(())
    }

    /// Mencoba nama demi nama sampai `claim` berhasil.
    fn commit(
        &self,
        mut claim: impl FnMut(&Path) -> std::io::Result<()>,
    ) -> Result<PathBuf, ConvertError> {
        let mut attempt = 0;
        loop {
            let path = self.path(attempt);
            match claim(&path) {
                Ok(()) => return Ok(path),
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.into()),
                Err(_) if !self.rename || attempt >= MAX_RENAMES => return Err(self.exists(&path)),
                Err(_) => attempt += 1,
            }
        }
    }

    /// `fill` menulis dan memeriksa file sementara sebelum file itu diberi nama.
    fn write(
        &self,
        cancel: &CancelToken,
        fill: impl FnOnce(&mut File, &Path) -> Result<(), ConvertError>,
    ) -> Result<(PathBuf, u64), ConvertError> {
        self.check()?;
        let mut builder = tempfile::Builder::new();
        builder.prefix(".convertergue-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Tempfile bawaannya 0600; pakai izin file biasa (tetap mengikuti umask).
            builder.permissions(std::fs::Permissions::from_mode(0o666));
        }
        let mut staged = builder.tempfile_in(self.dir)?;
        let path = staged.path().to_owned();
        fill(staged.as_file_mut(), &path)?;
        let bytes = staged.as_file().metadata()?.len();
        cancel.check()?;
        let mut staged = Some(staged);
        let output = self.commit(|path| match staged.take() {
            Some(file) => file.persist_noclobber(path).map(|_| ()).or_else(|refused| {
                if refused.error.kind() == std::io::ErrorKind::AlreadyExists {
                    staged = Some(refused.file);
                    return Err(refused.error);
                }
                replace_claimed(refused.file, path).map_err(|(file, error)| {
                    staged = Some(file);
                    error
                })
            }),
            None => Err(std::io::Error::other("file sementara hilang")),
        })?;
        Ok((output, bytes))
    }

    fn commit_dir(&self, staged: &Path) -> Result<PathBuf, ConvertError> {
        self.commit(|path| {
            if cfg!(windows) {
                // Untuk tujuan yang sudah ada, Windows menjawab "access denied" (bukan
                // "already exists") dan folder kosong bisa terganti. Periksa dulu.
                let taken = || std::io::Error::from(std::io::ErrorKind::AlreadyExists);
                if path.symlink_metadata().is_ok() {
                    return Err(taken());
                }
                return std::fs::rename(staged, path).map_err(|e| {
                    if path.symlink_metadata().is_ok() {
                        taken()
                    } else {
                        e
                    }
                });
            }
            // Di Unix, rename bisa mengganti folder kosong. Klaim namanya dulu dengan create_dir.
            std::fs::create_dir(path)?;
            std::fs::rename(staged, path).inspect_err(|_| {
                let _ = std::fs::remove_dir(path);
            })
        })
    }
}

/// exFAT dan sebagian drive jaringan tidak bisa rename tanpa menimpa. Di sana namanya dipesan
/// dulu dengan file kosong baru, lalu file kosong milik sendiri itu yang diganti dengan hasil.
fn replace_claimed(
    staged: NamedTempFile,
    path: &Path,
) -> Result<(), (NamedTempFile, std::io::Error)> {
    if let Err(e) = File::create_new(path) {
        return Err((staged, e));
    }
    staged.persist(path).map(|_| ()).map_err(|e| {
        let _ = std::fs::remove_file(path);
        (e.file, e.error)
    })
}

fn stem(input: &Path, format: Format) -> Result<String, ConvertError> {
    input
        .file_name()
        .map(|n| format.stem(&n.to_string_lossy()).to_owned())
        .ok_or_else(|| {
            ConvertError::new(
                ErrorCode::NotFound,
                tr!("nama file tidak valid", "invalid file name"),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exfat_path_never_replaces_someone_elses_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let staged = || {
            let mut file = NamedTempFile::new_in(dir.path()).unwrap();
            file.write_all(b"baru").unwrap();
            file
        };
        let taken = dir.path().join("lama");
        std::fs::write(&taken, "lama").unwrap();
        let (_, error) = replace_claimed(staged(), &taken).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&taken).unwrap(), b"lama");

        let free = dir.path().join("kosong");
        replace_claimed(staged(), &free).unwrap();
        assert_eq!(std::fs::read(&free).unwrap(), b"baru");
    }
}
