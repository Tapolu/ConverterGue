use std::{fs::File, io::Read, path::Path};

use serde::{Deserialize, Serialize};

use crate::{ConvertError, ErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Bmp,
    Json,
    Csv,
    Toml,
}

impl Format {
    pub const ALL: [Format; 7] = [
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Bmp,
        Format::Json,
        Format::Csv,
        Format::Toml,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Json => "json",
            Format::Csv => "csv",
            Format::Toml => "toml",
        }
    }

    /// Ekstensi yang dikenali; yang pertama dipakai untuk file hasil.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Jpeg => &["jpg", "jpeg", "jfif"],
            Format::Png => &["png"],
            Format::Webp => &["webp"],
            Format::Bmp => &["bmp"],
            Format::Json => &["json"],
            Format::Csv => &["csv"],
            Format::Toml => &["toml"],
        }
    }

    pub fn from_name(name: &str) -> Option<Format> {
        let name = name.trim_start_matches('.').to_ascii_lowercase();
        Format::ALL
            .into_iter()
            .find(|f| f.id() == name || f.extensions().contains(&name.as_str()))
    }

    pub fn is_image(self) -> bool {
        matches!(
            self,
            Format::Png | Format::Jpeg | Format::Webp | Format::Bmp
        )
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub format: Format,
    #[cfg_attr(test, ts(type = "number"))]
    pub bytes: u64,
    /// `false` jika isi file dan ekstensinya berbeda (misalnya PNG bernama .jpg).
    pub extension_matches: bool,
}

fn sniff(head: &[u8]) -> Option<Format> {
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
    } else {
        None
    }
}

/// Mengenali format dari isi file. Ekstensi hanya dipakai untuk membedakan format teks.
pub fn detect(path: &Path) -> Result<Detection, ConvertError> {
    // Cek metadata dulu: membuka FIFO bisa menggantung.
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(ConvertError::new(
            ErrorCode::UnsupportedFormat,
            "bukan file biasa",
        ));
    }
    if meta.len() == 0 {
        return Err(ConvertError::new(ErrorCode::CorruptInput, "file kosong"));
    }
    let mut head = Vec::new();
    File::open(path)?.take(8192).read_to_end(&mut head)?;
    let by_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(Format::from_name);

    let format = match (sniff(&head), by_ext) {
        (Some(found), _) => found,
        (None, Some(ext)) if ext.is_image() => {
            return Err(ConvertError::new(
                ErrorCode::FormatMismatch,
                format!("ekstensinya {}, tapi isinya bukan {0}", ext.id()),
            ));
        }
        (None, Some(ext)) if !head.contains(&0) => ext,
        _ => {
            return Err(ConvertError::new(
                ErrorCode::UnsupportedFormat,
                "format file tidak dikenali",
            ));
        }
    };
    Ok(Detection {
        format,
        bytes: meta.len(),
        extension_matches: by_ext == Some(format),
    })
}
