use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{ConvertError, Engine, ErrorCode, Format, Options, data, detect, find_route, picture};

#[derive(Debug, Clone)]
pub struct Request {
    pub input: PathBuf,
    /// Harus sudah ada. `None` berarti folder yang sama dengan file asal.
    pub output_dir: Option<PathBuf>,
    pub target: Format,
    pub options: Options,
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
pub fn convert(request: &Request) -> Result<Outcome, ConvertError> {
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
    let output = output_path(input, dir, *target)?;
    let exists = || {
        ConvertError::new(
            ErrorCode::OutputExists,
            format!("file tujuan sudah ada: {}", output.display()),
        )
    };
    // Gagal cepat; jaminan tidak menimpa tetap dari persist_noclobber di bawah.
    if output.symlink_metadata().is_ok() {
        return Err(exists());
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
        Engine::NativeImage => picture::convert(input, found.format, *target, options, file)?,
        Engine::NativeData => data::convert(input, found.format, *target, options, file)?,
    });
    file.sync_all()?;
    match route.engine {
        Engine::NativeImage => picture::verify(staged.path(), *target)?,
        Engine::NativeData => data::verify(staged.path(), *target, options)?,
    }
    let output_bytes = staged.as_file().metadata()?.len();
    staged.persist_noclobber(&output).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            exists()
        } else {
            e.error.into()
        }
    })?;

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

fn output_path(input: &Path, dir: &Path, target: Format) -> Result<PathBuf, ConvertError> {
    let mut name = input
        .file_stem()
        .ok_or_else(|| ConvertError::new(ErrorCode::NotFound, "nama file tidak valid"))?
        .to_owned();
    name.push(".");
    name.push(target.extensions()[0]);
    Ok(dir.join(name))
}
