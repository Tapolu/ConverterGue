use std::{fs::File, io::Read, path::Path};

use serde::{Deserialize, Serialize};

use crate::{ConvertError, ErrorCode, lang::tr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Bmp,
    /// Foto iPhone. Hanya bisa dibaca, dan hanya di macOS.
    Heic,
    Pdf,
    Json,
    Csv,
    Toml,
    Yaml,
    Txt,
    Md,
    Html,
    Zip,
    Tar,
    #[serde(rename = "tar.gz")]
    TarGz,
    Gz,
    Mp3,
    Wav,
    Flac,
    Ogg,
    M4a,
    Mp4,
    Mov,
    Webm,
    Mkv,
    /// Folder biasa: sumber untuk arsip baru, atau hasil ekstrak.
    Folder,
}

impl Format {
    pub const ALL: [Format; 27] = [
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Bmp,
        Format::Heic,
        Format::Pdf,
        Format::Json,
        Format::Csv,
        Format::Toml,
        Format::Yaml,
        Format::Txt,
        Format::Md,
        Format::Html,
        Format::Zip,
        Format::Tar,
        Format::TarGz,
        Format::Gz,
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Mp4,
        Format::Mov,
        Format::Webm,
        Format::Mkv,
        Format::Folder,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Heic => "heic",
            Format::Pdf => "pdf",
            Format::Json => "json",
            Format::Csv => "csv",
            Format::Toml => "toml",
            Format::Yaml => "yaml",
            Format::Txt => "txt",
            Format::Md => "md",
            Format::Html => "html",
            Format::Zip => "zip",
            Format::Tar => "tar",
            Format::TarGz => "tar.gz",
            Format::Gz => "gz",
            Format::Mp3 => "mp3",
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Ogg => "ogg",
            Format::M4a => "m4a",
            Format::Mp4 => "mp4",
            Format::Mov => "mov",
            Format::Webm => "webm",
            Format::Mkv => "mkv",
            Format::Folder => "folder",
        }
    }

    /// Ekstensi yang dikenali; yang pertama dipakai untuk file hasil.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Jpeg => &["jpg", "jpeg", "jfif"],
            Format::Png => &["png"],
            Format::Webp => &["webp"],
            Format::Bmp => &["bmp"],
            Format::Heic => &["heic", "heif"],
            Format::Pdf => &["pdf"],
            Format::Json => &["json"],
            Format::Csv => &["csv"],
            Format::Toml => &["toml"],
            Format::Yaml => &["yaml", "yml"],
            Format::Txt => &["txt", "text", "log"],
            Format::Md => &["md", "markdown"],
            Format::Html => &["html", "htm"],
            Format::Zip => &["zip"],
            Format::Tar => &["tar"],
            Format::TarGz => &["tar.gz", "tgz"],
            Format::Gz => &["gz"],
            Format::Mp3 => &["mp3"],
            Format::Wav => &["wav", "wave"],
            Format::Flac => &["flac"],
            Format::Ogg => &["ogg", "oga", "opus"],
            Format::M4a => &["m4a", "m4b"],
            Format::Mp4 => &["mp4", "m4v"],
            Format::Mov => &["mov", "qt"],
            Format::Webm => &["webm"],
            Format::Mkv => &["mkv"],
            Format::Folder => &[],
        }
    }

    pub fn from_name(name: &str) -> Option<Format> {
        let name = name.trim_start_matches('.').to_ascii_lowercase();
        Format::ALL
            .into_iter()
            .find(|f| f.id() == name || f.extensions().contains(&name.as_str()))
    }

    fn from_path(path: &Path) -> Option<Format> {
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        // TarGz dicek lebih dulu karena ".tar.gz" juga berakhiran ".gz".
        [Format::TarGz]
            .into_iter()
            .chain(Format::ALL)
            .find(|f| f.extension_in(&name).is_some())
    }

    /// Ekstensi format ini yang dipakai `name` (huruf kecil), tanpa titik.
    fn extension_in(self, name: &str) -> Option<&'static str> {
        self.extensions().iter().copied().find(|e| {
            name.strip_suffix(e)
                .and_then(|rest| rest.strip_suffix('.'))
                .is_some_and(|rest| !rest.is_empty())
        })
    }

    /// Nama file tanpa ekstensi, termasuk ekstensi ganda seperti `.tar.gz`.
    pub(crate) fn stem(self, name: &str) -> &str {
        if self == Format::Folder {
            return name;
        }
        match self.extension_in(&name.to_ascii_lowercase()) {
            Some(ext) => &name[..name.len() - ext.len() - 1],
            None => match name.rfind('.') {
                Some(dot) if dot > 0 => &name[..dot],
                _ => name,
            },
        }
    }

    pub fn is_image(self) -> bool {
        matches!(
            self,
            Format::Png | Format::Jpeg | Format::Webp | Format::Bmp
        )
    }

    pub fn is_audio(self) -> bool {
        matches!(
            self,
            Format::Mp3 | Format::Wav | Format::Flac | Format::Ogg | Format::M4a
        )
    }

    pub fn is_video(self) -> bool {
        matches!(self, Format::Mp4 | Format::Mov | Format::Webm | Format::Mkv)
    }

    /// Format yang punya tanda pengenal di isinya, jadi ekstensi saja tidak cukup.
    fn is_binary(&self) -> bool {
        matches!(self, Format::Pdf | Format::Heic)
            || self.is_image()
            || self.is_archive()
            || self.is_audio()
            || self.is_video()
    }

    pub fn is_archive(self) -> bool {
        matches!(self, Format::Zip | Format::Tar | Format::TarGz | Format::Gz)
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub format: Format,
    /// Selalu 0 untuk folder.
    #[cfg_attr(test, ts(type = "number"))]
    pub bytes: u64,
    /// `false` jika isi file dan ekstensinya berbeda (misalnya PNG bernama .jpg).
    pub extension_matches: bool,
}

fn is_tar(head: &[u8]) -> bool {
    head.get(257..262) == Some(b"ustar")
}

fn sniff(head: &[u8], by_ext: Option<Format>) -> Option<Format> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(Format::Webp)
    } else if head.len() >= 18
        && head.starts_with(b"BM")
        && matches!(head[14], 12 | 40 | 52 | 56 | 64 | 108 | 124)
        && head[15..18] == [0, 0, 0]
    {
        Some(Format::Bmp)
    } else if head.starts_with(b"%PDF-") {
        Some(Format::Pdf)
    } else if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        Some(Format::Zip)
    } else if head.starts_with(&[0x1F, 0x8B, 8]) {
        let mut inner = Vec::new();
        // Gagal membaca awal isinya bukan masalah di sini; ekstraknya yang akan melaporkan.
        let _ = flate2::read::GzDecoder::new(head)
            .take(512)
            .read_to_end(&mut inner);
        if is_tar(&inner) || by_ext == Some(Format::TarGz) {
            Some(Format::TarGz)
        } else {
            Some(Format::Gz)
        }
    } else if is_tar(head) {
        Some(Format::Tar)
    } else {
        sniff_media(head, by_ext)
    }
}

/// Isi boks `ftyp` setelah merek utama dan versinya: daftar merek yang juga dipatuhi.
fn is_heic(head: &[u8]) -> bool {
    let size = head
        .first_chunk::<4>()
        .map_or(0, |b| u32::from_be_bytes(*b) as usize);
    let brands = head.get(16..size.min(head.len())).unwrap_or_default();
    brands
        .as_chunks::<4>()
        .0
        .iter()
        .any(|b| matches!(b, b"heic" | b"heix" | b"heim" | b"heis"))
}

fn sniff_media(head: &[u8], by_ext: Option<Format>) -> Option<Format> {
    if head.starts_with(b"ID3") {
        return Some(Format::Mp3);
    }
    if head.starts_with(b"fLaC") {
        return Some(Format::Flac);
    }
    if head.starts_with(b"OggS") {
        return Some(Format::Ogg);
    }
    if head.len() >= 12 && matches!(&head[..4], b"RIFF" | b"RF64") && &head[8..12] == b"WAVE" {
        return Some(Format::Wav);
    }
    if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        let intro = &head[..head.len().min(64)];
        let webm = intro.windows(4).any(|w| w == b"webm");
        return Some(if webm { Format::Webm } else { Format::Mkv });
    }
    match head.get(4..8) {
        Some(b"ftyp") => {
            return match head.get(8..12)? {
                b"qt  " => Some(Format::Mov),
                b"M4A " | b"M4B " => Some(Format::M4a),
                // Gambar HEIC dan AVIF memakai wadah yang sama.
                b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" => Some(Format::Heic),
                // `mif1` dipakai HEIC dan AVIF; yang membedakan daftar merek di belakangnya.
                b"mif1" | b"msf1" => is_heic(head).then_some(Format::Heic),
                b"avif" | b"avis" => None,
                _ if by_ext == Some(Format::M4a) => Some(Format::M4a),
                _ => Some(Format::Mp4),
            };
        }
        // MOV lama tidak punya ftyp.
        Some(b"moov" | b"mdat" | b"wide" | b"free" | b"skip") if by_ext == Some(Format::Mov) => {
            return by_ext;
        }
        _ => {}
    }
    // Tanda awal frame MP3 hanya 11 bit, jadi baru dipercaya kalau ekstensinya cocok.
    let frame = matches!(head, [0xFF, b, ..] if b & 0xE0 == 0xE0 && b & 0x06 != 0);
    (frame && by_ext == Some(Format::Mp3)).then_some(Format::Mp3)
}

/// Mengenali format dari isi file. Ekstensi hanya dipakai untuk membedakan format teks.
pub fn detect(path: &Path) -> Result<Detection, ConvertError> {
    // Cek metadata dulu: membuka FIFO bisa menggantung.
    let meta = std::fs::metadata(path)?;
    if meta.is_dir() {
        return Ok(Detection {
            format: Format::Folder,
            bytes: 0,
            extension_matches: true,
        });
    }
    let unknown = || {
        ConvertError::new(
            ErrorCode::UnsupportedFormat,
            tr!("format file tidak dikenali", "file format not recognized"),
        )
    };
    if !meta.is_file() {
        return Err(unknown());
    }
    if meta.len() == 0 {
        return Err(ConvertError::new(
            ErrorCode::CorruptInput,
            tr!("file kosong", "the file is empty"),
        ));
    }
    let mut head = Vec::new();
    File::open(path)?.take(8192).read_to_end(&mut head)?;
    let by_ext = Format::from_path(path);

    let format = match (sniff(&head, by_ext), by_ext) {
        // DOCX, JAR, EPUB, dan lainnya juga berisi ZIP; jangan disamakan dengan arsip.
        (Some(Format::Zip), None) if path.extension().is_some() => return Err(unknown()),
        (Some(found), _) => found,
        (None, Some(ext)) if ext.is_binary() => {
            let ext = ext.id();
            return Err(ConvertError::new(
                ErrorCode::FormatMismatch,
                tr!(
                    "ekstensinya {ext}, tapi isinya bukan {ext}",
                    "the extension is {ext}, but the content is not {ext}"
                ),
            ));
        }
        (None, Some(ext)) if !head.contains(&0) => ext,
        _ => return Err(unknown()),
    };
    Ok(Detection {
        format,
        bytes: meta.len(),
        extension_matches: by_ext == Some(format)
            || (format == Format::TarGz && by_ext == Some(Format::Gz)),
    })
}
