use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{
    CancelToken, ConvertError, Engine, ErrorCode, Format, Options, data, detect, find_route,
    picture,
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

fn run(request: &Request, cancel: &CancelToken) -> Result<Outcome, ConvertError> {
    let Request {
        input,
        target,
        options,
        ..
    } = request;
    let found = detect(input)?;
    let route = find_route(found.format, *target)?;
    options.validate(route)?;

    let dir = match &request.output_dir {
        Some(dir) => dir.as_path(),
        None => match input.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        },
    };
    if !dir.is_dir() {
        return Err(ConvertError::new(
            ErrorCode::NotFound,
            format!("folder tujuan tidak ada: {}", dir.display()),
        ));
    }
    let mut output = output_path(input, dir, *target, 0)?;
    let exists = |path: &Path| {
        ConvertError::new(
            ErrorCode::OutputExists,
            format!("file tujuan sudah ada: {}", path.display()),
        )
    };
    // Gagal cepat; jaminan tidak menimpa tetap dari persist_noclobber di bawah.
    if !request.rename_on_conflict && output.symlink_metadata().is_ok() {
        return Err(exists(&output));
    }

    let mut builder = tempfile::Builder::new();
    builder.prefix(".convertergue-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Tempfile bawaannya 0600; pakai izin file biasa (tetap mengikuti umask).
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    let mut staged = builder.tempfile_in(dir)?;
    let mut warnings = Vec::new();
    if !found.extension_matches {
        warnings.push(format!(
            "ekstensi file tidak sesuai, isinya {}",
            found.format.id()
        ));
    }
    let file = staged.as_file_mut();
    warnings.extend(match route.engine {
        Engine::NativeImage => {
            picture::convert(input, found.format, *target, options, file, cancel)?
        }
        Engine::NativeData => data::convert(input, found.format, *target, options, file, cancel)?,
    });
    file.sync_all()?;
    match route.engine {
        Engine::NativeImage => picture::verify(staged.path(), *target, cancel)?,
        Engine::NativeData => data::verify(staged.path(), *target, options)?,
    }
    let output_bytes = staged.as_file().metadata()?.len();
    cancel.check()?;
    let mut attempt = 0;
    while let Err(e) = staged.persist_noclobber(&output) {
        if e.error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e.error.into());
        }
        attempt += 1;
        if !request.rename_on_conflict || attempt > MAX_RENAMES {
            return Err(exists(&output));
        }
        staged = e.file;
        output = output_path(input, dir, *target, attempt)?;
    }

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

fn output_path(
    input: &Path,
    dir: &Path,
    target: Format,
    attempt: u32,
) -> Result<PathBuf, ConvertError> {
    let mut name = input
        .file_stem()
        .ok_or_else(|| ConvertError::new(ErrorCode::NotFound, "nama file tidak valid"))?
        .to_owned();
    if attempt > 0 {
        name.push(format!(" ({attempt})"));
    }
    name.push(".");
    name.push(target.extensions()[0]);
    Ok(dir.join(name))
}
