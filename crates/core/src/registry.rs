use serde::{Deserialize, Serialize};

use crate::{
    ConvertError, ErrorCode, Format,
    Format::*,
    lang::{Text, tr},
    media::VideoQuality,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    NativeImage,
    NativeData,
    NativeText,
    NativeArchive,
    NativePdf,
    /// Dekoder bawaan sistem operasi (saat ini `sips` di macOS).
    SystemImage,
    /// FFmpeg milik pengguna; rutenya hanya ada kalau sudah diaktifkan.
    Ffmpeg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Convert,
    Extract,
    Pack,
    /// Satu file per halaman, dikumpulkan dalam folder baru.
    Pages,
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
            (Pdf, Png | Jpeg) => Operation::Pages,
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

const fn pdf(input: Format, output: Format, lossy: bool, note: Text) -> Route {
    route(Engine::NativePdf, input, output, lossy, note)
}

#[cfg(target_os = "macos")]
const fn heic(output: Format, note: Text) -> Route {
    route(Engine::SystemImage, Format::Heic, output, true, note)
}

const fn archive(input: Format, output: Format, note: Text) -> Route {
    route(Engine::NativeArchive, input, output, true, note)
}

const fn media(input: Format, output: Format, lossy: bool, note: Text) -> Route {
    route(Engine::Ffmpeg, input, output, lossy, note)
}

#[cfg(target_os = "macos")]
const HEIC_TO_IMAGE: Text = Text {
    id: "Hanya foto utama: HDR, Live Photo, dan metadata tidak ikut",
    en: "Main photo only: HDR, Live Photo, and metadata are not kept",
};
#[cfg(target_os = "macos")]
const HEIC_TO_JPG: Text = Text {
    id: "Hanya foto utama, dikompres ulang: HDR, Live Photo, dan metadata tidak ikut",
    en: "Main photo only, recompressed: HDR, Live Photo, and metadata are not kept",
};
const IMAGE_TO_PDF: Text = Text {
    id: "Satu halaman mengikuti bentuk gambar; EXIF dihapus",
    en: "One page shaped like the image; EXIF removed",
};
const IMAGES_TO_PDF: Text = Text {
    id: "Satu halaman per gambar, urut nama; isi folder selain gambar dilewati",
    en: "One page per image, in name order; other folder contents are skipped",
};
const PDF_TO_IMAGE: Text = Text {
    id: "Satu gambar per halaman di folder baru; teks tidak bisa disalin lagi",
    en: "One image per page in a new folder; text can no longer be selected",
};
const PDF_TO_TXT: Text = Text {
    id: "Hanya teks; tata letak, tabel, dan gambar hilang; sebagian huruf bisa tidak terbaca",
    en: "Text only; layout, tables, and images are lost; some characters may not be readable",
};
const TXT_TO_PDF: Text = Text {
    id: "Halaman A4, satu jenis huruf",
    en: "A4 pages, one typeface",
};
const MD_TO_PDF: Text = Text {
    id: "Tata letak sederhana; tebal, miring, dan gambar tidak ikut",
    en: "Simple layout; bold, italics, and images are not kept",
};
const LOSSY_AUDIO: Text = Text {
    id: "Kompresi lossy, kecuali codec-nya sudah cocok",
    en: "Lossy compression, unless the codec already matches",
};
const LOSSLESS_AUDIO: Text = Text {
    id: "Suara tetap; ukuran bisa jauh lebih besar",
    en: "Sound unchanged; the file can be much larger",
};
const FROM_VIDEO: Text = Text {
    id: "Mengambil suara dari video",
    en: "Takes the sound from the video",
};
const TO_MP4: Text = Text {
    id: "Video H.264, suara AAC; subtitle dan metadata tidak ikut",
    en: "H.264 video, AAC audio; subtitles and metadata are not kept",
};
const TO_WEBM: Text = Text {
    id: "Video VP9, suara Opus; prosesnya lama; subtitle dan metadata tidak ikut",
    en: "VP9 video, Opus audio; slow; subtitles and metadata are not kept",
};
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
    #[cfg(target_os = "macos")]
    heic(Jpeg, HEIC_TO_JPG),
    #[cfg(target_os = "macos")]
    heic(Png, HEIC_TO_IMAGE),
    #[cfg(target_os = "macos")]
    heic(Webp, HEIC_TO_IMAGE),
    #[cfg(target_os = "macos")]
    heic(Bmp, HEIC_TO_IMAGE),
    #[cfg(target_os = "macos")]
    heic(Pdf, HEIC_TO_JPG),
    pdf(Png, Pdf, false, IMAGE_TO_PDF),
    pdf(Jpeg, Pdf, false, IMAGE_TO_PDF),
    pdf(Webp, Pdf, false, IMAGE_TO_PDF),
    pdf(Bmp, Pdf, false, IMAGE_TO_PDF),
    pdf(Folder, Pdf, true, IMAGES_TO_PDF),
    pdf(Pdf, Png, true, PDF_TO_IMAGE),
    pdf(Pdf, Jpeg, true, PDF_TO_IMAGE),
    pdf(Pdf, Txt, true, PDF_TO_TXT),
    pdf(Txt, Pdf, false, TXT_TO_PDF),
    pdf(Md, Pdf, true, MD_TO_PDF),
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
    media(Mp3, Wav, false, LOSSLESS_AUDIO),
    media(Mp3, Flac, false, LOSSLESS_AUDIO),
    media(Mp3, Ogg, true, LOSSY_AUDIO),
    media(Mp3, M4a, true, LOSSY_AUDIO),
    media(Wav, Mp3, true, LOSSY_AUDIO),
    media(Wav, Flac, false, LOSSLESS_AUDIO),
    media(Wav, Ogg, true, LOSSY_AUDIO),
    media(Wav, M4a, true, LOSSY_AUDIO),
    media(Flac, Mp3, true, LOSSY_AUDIO),
    media(Flac, Wav, false, LOSSLESS_AUDIO),
    media(Flac, Ogg, true, LOSSY_AUDIO),
    media(Flac, M4a, true, LOSSY_AUDIO),
    media(Ogg, Mp3, true, LOSSY_AUDIO),
    media(Ogg, Wav, false, LOSSLESS_AUDIO),
    media(Ogg, Flac, false, LOSSLESS_AUDIO),
    media(Ogg, M4a, true, LOSSY_AUDIO),
    media(M4a, Mp3, true, LOSSY_AUDIO),
    media(M4a, Wav, false, LOSSLESS_AUDIO),
    media(M4a, Flac, false, LOSSLESS_AUDIO),
    media(M4a, Ogg, true, LOSSY_AUDIO),
    media(Mp4, Mp4, true, TO_MP4),
    media(Mp4, Webm, true, TO_WEBM),
    media(Mp4, Mp3, true, FROM_VIDEO),
    media(Mp4, M4a, true, FROM_VIDEO),
    media(Mp4, Wav, true, FROM_VIDEO),
    media(Mov, Mp4, true, TO_MP4),
    media(Mov, Webm, true, TO_WEBM),
    media(Mov, Mp3, true, FROM_VIDEO),
    media(Mov, M4a, true, FROM_VIDEO),
    media(Mov, Wav, true, FROM_VIDEO),
    media(Webm, Mp4, true, TO_MP4),
    media(Webm, Webm, true, TO_WEBM),
    media(Webm, Mp3, true, FROM_VIDEO),
    media(Webm, M4a, true, FROM_VIDEO),
    media(Webm, Wav, true, FROM_VIDEO),
    media(Mkv, Mp4, true, TO_MP4),
    media(Mkv, Webm, true, TO_WEBM),
    media(Mkv, Mp3, true, FROM_VIDEO),
    media(Mkv, M4a, true, FROM_VIDEO),
    media(Mkv, Wav, true, FROM_VIDEO),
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
    /// Lebar maksimum gambar atau video. Proporsi dijaga dan gambar tidak pernah diperbesar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Tinggi maksimum gambar atau video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Pemisah kolom CSV, satu karakter ASCII (bawaan koma).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<char>,
    /// Tambahkan kutip tunggal di depan sel CSV yang bisa dibaca spreadsheet sebagai rumus.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_csv: Option<bool>,
    /// Kualitas video. Kosong: disalin tanpa encode ulang kalau bisa, selain itu `medium`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_quality: Option<VideoQuality>,
    /// Bitrate suara 32-320 kbps. Kosong: disalin kalau bisa, selain itu bawaan per format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_kbps: Option<u32>,
    /// Kerapatan gambar dari halaman PDF, 36-600 (bawaan 150).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dpi: Option<u32>,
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
            let resizable = matches!(route.engine, Engine::NativeImage | Engine::SystemImage)
                && route.output.is_image();
            if !resizable && !route.output.is_video() {
                return invalid(tr!(
                    "ukuran hanya berlaku untuk gambar dan video",
                    "size only applies to images and video"
                ));
            }
            if self.width == Some(0) || self.height == Some(0) {
                return invalid(tr!(
                    "ukuran minimal 1 piksel",
                    "size must be at least 1 pixel"
                ));
            }
            // H.264 butuh sisi genap, jadi 1 piksel tidak mungkin.
            if route.output.is_video() && (self.width == Some(1) || self.height == Some(1)) {
                return invalid(tr!(
                    "ukuran video minimal 2 piksel",
                    "video size must be at least 2 pixels"
                ));
            }
        }
        if self.video_quality.is_some() && !route.output.is_video() {
            return invalid(tr!(
                "kualitas video hanya berlaku untuk hasil video",
                "video quality only applies to video output"
            ));
        }
        if let Some(kbps) = self.audio_kbps {
            if !matches!(route.output, Mp3 | Ogg | M4a) {
                return invalid(tr!(
                    "bitrate hanya berlaku untuk hasil MP3, OGG, dan M4A",
                    "bitrate only applies to MP3, OGG, and M4A output"
                ));
            }
            if !(32..=320).contains(&kbps) {
                return invalid(tr!(
                    "bitrate harus 32-320 kbps",
                    "bitrate must be 32-320 kbps"
                ));
            }
        }
        if let Some(dpi) = self.dpi {
            if route.operation != Operation::Pages {
                return invalid(tr!(
                    "dpi hanya berlaku untuk PDF ke gambar",
                    "DPI only applies to PDF to image"
                ));
            }
            if !(36..=600).contains(&dpi) {
                return invalid(tr!("dpi harus 36-600", "DPI must be 36-600"));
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
