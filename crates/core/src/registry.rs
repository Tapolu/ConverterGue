use serde::Serialize;

use crate::{ConvertError, ErrorCode, Format};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    NativeImage,
    NativeData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Convert,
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
    pub note: &'static str,
}

const fn image(input: Format, output: Format, lossy: bool, note: &'static str) -> Route {
    Route {
        input,
        output,
        operation: Operation::Convert,
        engine: Engine::NativeImage,
        lossy,
        note,
    }
}

const fn data(input: Format, output: Format, lossy: bool, note: &'static str) -> Route {
    Route {
        input,
        output,
        operation: Operation::Convert,
        engine: Engine::NativeData,
        lossy,
        note,
    }
}

const TO_JPEG: &str = "Kompresi lossy; transparansi jadi putih; EXIF dihapus";
const TO_PNG: &str = "Piksel tetap; EXIF dihapus";
const TO_WEBP: &str = "WebP lossless 8-bit; EXIF dihapus";
const TO_BMP: &str = "8-bit; transparansi jadi putih; EXIF dan profil warna dihapus";

const ROUTES: &[Route] = &[
    image(Format::Png, Format::Jpeg, true, TO_JPEG),
    image(Format::Png, Format::Webp, true, TO_WEBP),
    image(Format::Png, Format::Bmp, true, TO_BMP),
    image(Format::Jpeg, Format::Png, false, TO_PNG),
    image(Format::Jpeg, Format::Webp, false, TO_WEBP),
    image(Format::Jpeg, Format::Bmp, true, TO_BMP),
    image(Format::Webp, Format::Png, false, TO_PNG),
    image(Format::Webp, Format::Jpeg, true, TO_JPEG),
    image(Format::Webp, Format::Bmp, true, TO_BMP),
    image(Format::Bmp, Format::Png, false, TO_PNG),
    image(Format::Bmp, Format::Jpeg, true, TO_JPEG),
    image(Format::Bmp, Format::Webp, false, TO_WEBP),
    data(
        Format::Json,
        Format::Csv,
        true,
        "Hanya array berisi objek datar; tipe data dan null jadi teks",
    ),
    data(
        Format::Csv,
        Format::Json,
        false,
        "Baris pertama jadi nama kolom; semua nilai jadi teks",
    ),
    data(
        Format::Json,
        Format::Toml,
        false,
        "Root harus objek; null ditolak",
    ),
    data(
        Format::Toml,
        Format::Json,
        true,
        "Komentar hilang; tanggal jadi teks",
    ),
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
            ConvertError::new(
                ErrorCode::UnsupportedFormat,
                format!(
                    "{} ke {} tidak didukung; pilihan: {}",
                    input.id(),
                    output.id(),
                    targets.join(", ")
                ),
            )
        })
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Kualitas JPEG 1-100 (bawaan 85).
    pub quality: Option<u8>,
    /// Pemisah kolom CSV, satu karakter ASCII (bawaan koma).
    pub delimiter: Option<char>,
}

impl Options {
    pub(crate) fn validate(&self, route: &Route) -> Result<(), ConvertError> {
        let invalid = |m: &str| Err(ConvertError::new(ErrorCode::InvalidOptions, m));
        if let Some(q) = self.quality {
            if route.output != Format::Jpeg {
                return invalid("quality hanya berlaku untuk hasil JPEG");
            }
            if !(1..=100).contains(&q) {
                return invalid("quality harus 1-100");
            }
        }
        if let Some(d) = self.delimiter {
            if route.input != Format::Csv && route.output != Format::Csv {
                return invalid("delimiter hanya berlaku untuk CSV");
            }
            if !d.is_ascii() || matches!(d, '"' | '\r' | '\n' | '\0') {
                return invalid("delimiter harus satu karakter ASCII selain kutip atau baris baru");
            }
        }
        Ok(())
    }

    pub(crate) fn delimiter_byte(&self) -> u8 {
        self.delimiter.map_or(b',', |d| d as u8)
    }
}
