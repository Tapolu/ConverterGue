use serde::{Deserialize, Serialize};

use crate::{
    ConvertError, ErrorCode, Format,
    Format::*,
    lang::{Text, tr},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    NativeImage,
    NativeData,
    NativeText,
    NativeArchive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Convert,
    Extract,
    Pack,
}

/// Satu pasangan konversi yang benar-benar didukung. Tidak ada cross-product otomatis.
#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub input: Format,
    pub output: Format,
    pub operation: Operation,
    pub engine: Engine,
    /// `true` jika konversi ini bisa membuang informasi dari file asal.
    pub lossy: bool,
    #[cfg_attr(test, ts(type = "string"))]
    pub note: Text,
}

const fn route(engine: Engine, input: Format, output: Format, lossy: bool, note: Text) -> Route {
    Route {
        input,
        output,
        operation: match (input, output) {
            (_, Folder) => Operation::Extract,
            (Folder, _) => Operation::Pack,
            _ => Operation::Convert,
        },
        engine,
        lossy,
        note,
    }
}

const fn image(input: Format, output: Format, lossy: bool, note: Text) -> Route {
    route(Engine::NativeImage, input, output, lossy, note)
}

const fn data(input: Format, output: Format, lossy: bool, note: Text) -> Route {
    route(Engine::NativeData, input, output, lossy, note)
}

const fn text(input: Format, output: Format, lossy: bool, note: Text) -> Route {
    route(Engine::NativeText, input, output, lossy, note)
}

const fn archive(input: Format, output: Format, note: Text) -> Route {
    route(Engine::NativeArchive, input, output, true, note)
}

const TO_JPEG: Text = Text {
    id: "Kompresi lossy; transparansi jadi putih; EXIF dihapus",
    en: "Lossy compression; transparency becomes white; EXIF removed",
};
const TO_PNG: Text = Text {
    id: "Piksel tetap; EXIF dihapus",
    en: "Pixels unchanged; EXIF removed",
};
const TO_WEBP: Text = Text {
    id: "WebP lossless 8-bit; EXIF dihapus",
    en: "8-bit lossless WebP; EXIF removed",
};
const TO_BMP: Text = Text {
    id: "8-bit; transparansi jadi putih; EXIF dan profil warna dihapus",
    en: "8-bit; transparency becomes white; EXIF and color profile removed",
};
const TO_CSV: Text = Text {
    id: "Hanya array berisi objek datar; tipe data dan null jadi teks",
    en: "Only arrays of flat objects; types and null become text",
};
const FROM_CSV: Text = Text {
    id: "Baris pertama jadi nama kolom; semua nilai jadi teks",
    en: "The first row becomes column names; every value becomes text",
};
const TO_TOML: Text = Text {
    id: "Root harus objek; null ditolak",
    en: "The root must be an object; null is rejected",
};
const FROM_TOML: Text = Text {
    id: "Komentar hilang; tanggal jadi teks",
    en: "Comments are lost; dates become text",
};
const FROM_YAML: Text = Text {
    id: "Komentar hilang; alias dijabarkan; key jadi teks",
    en: "Comments are lost; aliases are expanded; keys become text",
};
const YAML_TO_TOML: Text = Text {
    id: "Root harus objek; null ditolak; komentar hilang",
    en: "The root must be an object; null is rejected; comments are lost",
};
const JSON_TO_YAML: Text = Text {
    id: "Struktur dan nilai tetap",
    en: "Structure and values unchanged",
};
const MD_TO_HTML: Text = Text {
    id: "HTML mentah dan link berbahaya dinonaktifkan",
    en: "Raw HTML and unsafe links are disabled",
};
const MD_TO_TXT: Text = Text {
    id: "Format teks (tebal, judul, tabel) hilang",
    en: "Formatting (bold, headings, tables) is lost",
};
const TXT_TO_HTML: Text = Text {
    id: "Teks ditampilkan apa adanya",
    en: "Text is shown as is",
};
const EXTRACT: Text = Text {
    id: "Diekstrak ke folder baru; link di dalam arsip dilewati",
    en: "Extracted to a new folder; links inside the archive are skipped",
};
const GUNZIP: Text = Text {
    id: "Isinya disimpan sebagai satu file",
    en: "The content is saved as a single file",
};
const PACK: Text = Text {
    id: "Seluruh isi folder; symlink dilewati",
    en: "Everything in the folder; symlinks are skipped",
};

const ROUTES: &[Route] = &[
    image(Png, Jpeg, true, TO_JPEG),
    image(Png, Webp, true, TO_WEBP),
    image(Png, Bmp, true, TO_BMP),
    image(Png, Png, false, TO_PNG),
    image(Jpeg, Png, false, TO_PNG),
    image(Jpeg, Webp, false, TO_WEBP),
    image(Jpeg, Bmp, true, TO_BMP),
    image(Jpeg, Jpeg, true, TO_JPEG),
    image(Webp, Png, false, TO_PNG),
    image(Webp, Jpeg, true, TO_JPEG),
    image(Webp, Bmp, true, TO_BMP),
    image(Webp, Webp, false, TO_WEBP),
    image(Bmp, Png, false, TO_PNG),
    image(Bmp, Jpeg, true, TO_JPEG),
    image(Bmp, Webp, false, TO_WEBP),
    image(Bmp, Bmp, true, TO_BMP),
    data(Json, Csv, true, TO_CSV),
    data(Json, Yaml, false, JSON_TO_YAML),
    data(Json, Toml, false, TO_TOML),
    data(Csv, Json, false, FROM_CSV),
    data(Csv, Yaml, false, FROM_CSV),
    data(Toml, Json, true, FROM_TOML),
    data(Toml, Yaml, true, FROM_TOML),
    data(Yaml, Json, true, FROM_YAML),
    data(Yaml, Csv, true, TO_CSV),
    data(Yaml, Toml, true, YAML_TO_TOML),
    text(Md, Html, false, MD_TO_HTML),
    text(Md, Txt, true, MD_TO_TXT),
    text(Txt, Html, false, TXT_TO_HTML),
    archive(Zip, Folder, EXTRACT),
    archive(Tar, Folder, EXTRACT),
    archive(TarGz, Folder, EXTRACT),
    archive(Gz, Folder, GUNZIP),
    archive(Folder, Zip, PACK),
    archive(Folder, Tar, PACK),
    archive(Folder, TarGz, PACK),
];

pub fn routes() -> &'static [Route] {
    ROUTES
}

pub fn find_route(input: Format, output: Format) -> Result<&'static Route, ConvertError> {
    ROUTES
        .iter()
        .find(|r| r.input == input && r.output == output)
        .ok_or_else(|| {
            let targets: Vec<_> = ROUTES
                .iter()
                .filter(|r| r.input == input)
                .map(|r| r.output.id())
                .collect();
            let (from, to, targets) = (input.id(), output.id(), targets.join(", "));
            let message = if targets.is_empty() {
                tr!(
                    "belum ada konversi dari {from}",
                    "no conversion from {from} yet"
                )
            } else {
                tr!(
                    "{from} ke {to} tidak didukung; pilihan: {targets}",
                    "{from} to {to} is not supported; choices: {targets}"
                )
            };
            ConvertError::new(ErrorCode::UnsupportedFormat, message)
        })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Options {
    /// Kualitas JPEG 1-100 (bawaan 85).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    /// Lebar maksimum gambar. Proporsi dijaga dan gambar tidak pernah diperbesar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Tinggi maksimum gambar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Pemisah kolom CSV, satu karakter ASCII (bawaan koma).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<char>,
    /// Tambahkan kutip tunggal di depan sel CSV yang bisa dibaca spreadsheet sebagai rumus.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_csv: Option<bool>,
}

impl Options {
    pub(crate) fn validate(&self, route: &Route) -> Result<(), ConvertError> {
        let invalid = |m| Err(ConvertError::new(ErrorCode::InvalidOptions, m));
        if let Some(q) = self.quality {
            if route.output != Jpeg {
                return invalid(tr!(
                    "quality hanya berlaku untuk hasil JPEG",
                    "quality only applies to JPEG output"
                ));
            }
            if !(1..=100).contains(&q) {
                return invalid(tr!("quality harus 1-100", "quality must be 1-100"));
            }
        }
        if self.width.is_some() || self.height.is_some() {
            if route.engine != Engine::NativeImage {
                return invalid(tr!(
                    "ukuran hanya berlaku untuk gambar",
                    "size only applies to images"
                ));
            }
            if self.width == Some(0) || self.height == Some(0) {
                return invalid(tr!(
                    "ukuran minimal 1 piksel",
                    "size must be at least 1 pixel"
                ));
            }
        }
        if let Some(d) = self.delimiter {
            if route.input != Csv && route.output != Csv {
                return invalid(tr!(
                    "delimiter hanya berlaku untuk CSV",
                    "delimiter only applies to CSV"
                ));
            }
            if !d.is_ascii() || matches!(d, '"' | '\r' | '\n' | '\0') {
                return invalid(tr!(
                    "delimiter harus satu karakter ASCII selain kutip atau baris baru",
                    "delimiter must be one ASCII character other than a quote or newline"
                ));
            }
        }
        if self.safe_csv.is_some() && route.output != Csv {
            return invalid(tr!(
                "CSV aman hanya berlaku untuk hasil CSV",
                "safe CSV only applies to CSV output"
            ));
        }
        Ok(())
    }

    /// Untuk preset: opsi harus sah untuk setidaknya satu konversi ke `target`.
    pub(crate) fn validate_for(&self, target: Format) -> Result<(), ConvertError> {
        let mut last = Err(ConvertError::new(
            ErrorCode::UnsupportedFormat,
            tr!("tujuan tidak didukung", "unsupported target"),
        ));
        for route in ROUTES.iter().filter(|r| r.output == target) {
            last = self.validate(route);
            if last.is_ok() {
                break;
            }
        }
        last
    }

    pub(crate) fn delimiter_byte(&self) -> u8 {
        self.delimiter.map_or(b',', |d| d as u8)
    }
}
