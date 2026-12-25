//! PDF dengan crate Rust murni (ADR 0006): `hayro` menggambar dan membaca teks, `krilla` membuat PDF.

use std::{
    cmp::Ordering,
    collections::{BTreeSet, HashSet},
    fs::File,
    io::{Read, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use hayro::{
    PixmapSettings, RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image as PdfImage,
        ImageDrawProps, InterpreterCache, InterpreterSettings, InterpreterWarning, SoftMask,
        TransformExt,
        font::{Glyph, GlyphRun},
        hayro_cmap::BfString,
        interpret_page,
    },
    hayro_syntax::{
        LoadPdfError, Pdf,
        object::{Array, Dict, Name, Object, Stream},
        page::Page,
    },
    kurbo::{self, BezPath},
    vello_cpu::color::palette::css::WHITE,
};
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageEncoder, ImageReader, RgbImage,
    codecs::{jpeg::JpegDecoder, jpeg::JpegEncoder, png::PngEncoder},
    metadata::Orientation,
};
use krilla::{
    Data, Document,
    geom::{Point, Size, Transform},
    image::{BitsPerComponent, CustomImage, Image, ImageColorspace},
    page::PageSettings,
    text::{Font, TextDirection},
};
use pulldown_cmark::{Event, Tag, TagEnd};

use crate::{CancelToken, ConvertError, ErrorCode, Format, lang::tr, picture, text};

const MAX_INPUT_BYTES: u64 = 256 << 20;
const MAX_PAGES: usize = 500;
const MAX_TEXT_PAGES: usize = 2000;
const MAX_PAGE_PIXELS: f64 = 40_000_000.0;
/// Piksel gambar non-JPEG disimpan di memori sampai PDF selesai ditulis.
const MAX_PIXEL_BYTES: usize = 1 << 30;
const DEFAULT_DPI: u32 = 150;
const MAX_TEXT_BYTES: usize = 10 << 20;

const A4: (f32, f32) = (595.0, 842.0);
const MARGIN: f32 = 56.0;
const BODY: f32 = 11.0;
const FONT: &[u8] = include_bytes!("../assets/NotoSans-Regular.ttf");

fn corrupt(message: impl Into<String>) -> ConvertError {
    ConvertError::new(ErrorCode::CorruptInput, message)
}

fn limit(message: impl Into<String>) -> ConvertError {
    ConvertError::new(ErrorCode::LimitExceeded, message)
}

fn internal(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::InternalError, e.to_string())
}

/// File yang rusak bisa membuat parser panic; itu kesalahan file, bukan alasan app berhenti.
fn guarded<T>(work: impl FnOnce() -> Result<T, ConvertError>) -> Result<T, ConvertError> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(corrupt(tr!(
            "PDF ini tidak bisa dibaca",
            "this PDF could not be read"
        )))
    })
}

fn read(path: &Path) -> Result<Vec<u8>, ConvertError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(limit(tr!(
            "file PDF maksimum 256 MB",
            "PDF files are limited to 256 MB"
        )));
    }
    Ok(bytes)
}

fn open(bytes: Vec<u8>) -> Result<Pdf, ConvertError> {
    let pdf = Pdf::new(bytes).map_err(|e| match e {
        LoadPdfError::Decryption(_) => ConvertError::new(
            ErrorCode::UnsupportedStructure,
            tr!(
                "PDF berpassword belum didukung",
                "password-protected PDFs are not supported yet"
            ),
        ),
        LoadPdfError::Invalid => corrupt(tr!("PDF rusak", "the PDF is damaged")),
    })?;
    if pdf.pages().is_empty() {
        return Err(corrupt(tr!("PDF tanpa halaman", "the PDF has no pages")));
    }
    // `hayro` melewati halaman yang tidak bisa dibaca tanpa memberi tahu.
    let declared = pdf
        .xref()
        .get::<Dict<'_>>(pdf.xref().root_id())
        .and_then(|root| root.get::<Dict<'_>>(b"Pages"))
        .and_then(|tree| tree.get::<usize>(b"Count"));
    if declared.is_some_and(|n| n > pdf.pages().len()) {
        return Err(corrupt(tr!(
            "sebagian halaman PDF rusak dan tidak bisa dibaca",
            "some pages of this PDF are damaged and cannot be read"
        )));
    }
    Ok(pdf)
}

pub(crate) fn check_pages(count: usize) -> Result<(), ConvertError> {
    if count > MAX_PAGES {
        return Err(limit(tr!(
            "maksimum {MAX_PAGES} halaman, file ini {count}",
            "the limit is {MAX_PAGES} pages, this file has {count}"
        )));
    }
    Ok(())
}

type Seen = Arc<Mutex<BTreeSet<u8>>>;

const BAD_FONT: u8 = 0;
const BAD_IMAGE: u8 = 1;
const BAD_ANNOTATION: u8 = 2;
const BAD_OTHER: u8 = 3;
const EMPTY_FIELD: u8 = 4;

/// Pengaturan `hayro` yang mencatat masalah, supaya isi yang hilang bisa diberi tahu.
fn watched() -> (InterpreterSettings, Seen) {
    let seen = Seen::default();
    let sink = seen.clone();
    let settings = InterpreterSettings {
        warning_sink: Arc::new(move |warning| {
            let kind = match warning {
                InterpreterWarning::UnsupportedFont => BAD_FONT,
                InterpreterWarning::ImageDecodeFailure => BAD_IMAGE,
                InterpreterWarning::UnresolvedAnnotationAppearance => BAD_ANNOTATION,
                _ => BAD_OTHER,
            };
            note(&sink, kind);
        }),
        ..InterpreterSettings::default()
    };
    (settings, seen)
}

fn note(seen: &Seen, kind: u8) {
    seen.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(kind);
}

fn report(seen: &Seen, images: bool, warnings: &mut Vec<String>) {
    for kind in seen.lock().unwrap_or_else(PoisonError::into_inner).iter() {
        warnings.push(match *kind {
            BAD_FONT => tr!(
                "ada huruf dengan font yang tidak didukung; teksnya bisa hilang atau berbeda",
                "some text uses an unsupported font and may be missing or look different"
            ),
            // Gambar memang tidak ikut di teks.
            BAD_IMAGE if !images => continue,
            BAD_IMAGE => tr!(
                "ada gambar di dalam PDF yang gagal dibuka dan tidak ikut",
                "some images inside the PDF could not be decoded and are missing"
            ),
            BAD_ANNOTATION => tr!(
                "ada anotasi yang tidak ikut",
                "some annotations were left out"
            ),
            EMPTY_FIELD => tr!(
                "ada isian formulir tanpa tampilan tersimpan yang tidak ikut",
                "some filled form fields have no stored appearance and were left out"
            ),
            _ => tr!(
                "sebagian isi PDF mungkin tidak ikut",
                "some PDF content may be missing"
            ),
        });
    }
}

/// `hayro` melewati isi halaman yang gagal didekode tanpa memberi tahu, jadi diperiksa di sini.
fn check_page(page: &Page<'_>, number: usize, seen: &Seen) -> Result<(), ConvertError> {
    let raw = page.raw();
    let streams: Vec<Stream<'_>> = match raw.get::<Stream<'_>>(b"Contents") {
        Some(stream) => vec![stream],
        None => raw
            .get::<Array<'_>>(b"Contents")
            .map(|a| a.iter::<Stream<'_>>().collect())
            .unwrap_or_default(),
    };
    // Sebagian filter mengembalikan hasil kosong untuk data rusak, bukan error.
    // Aliran kosong yang sah, setelah dikompresi, hanya beberapa byte.
    let broken = |s: &Stream<'_>| match s.decoded_data() {
        Ok(data) => data.is_empty() && s.raw_data().len() > 16,
        Err(_) => true,
    };
    if streams.iter().any(broken) {
        return Err(corrupt(tr!(
            "isi halaman {number} rusak atau tidak bisa dibuka",
            "the content of page {number} is damaged or cannot be decoded"
        )));
    }
    let annotations = raw.get::<Array<'_>>(b"Annots");
    for field in annotations.iter().flat_map(|a| a.iter::<Dict<'_>>()) {
        let widget = field
            .get::<Name<'_>>(b"Subtype")
            .is_some_and(|n| &*n == b"Widget");
        let filled = field.get::<Object<'_>>(b"V").is_some()
            || field
                .get::<Dict<'_>>(b"Parent")
                .is_some_and(|p| p.get::<Object<'_>>(b"V").is_some());
        if widget && filled && field.get::<Dict<'_>>(b"AP").is_none() {
            note(seen, EMPTY_FIELD);
        }
    }
    Ok(())
}

/// Menulis satu gambar per halaman ke `dir`, dan mengembalikan jumlah byte seluruhnya.
#[allow(clippy::too_many_arguments)]
pub(crate) fn to_images(
    input: &Path,
    to: Format,
    dpi: Option<u32>,
    quality: Option<u8>,
    dir: &Path,
    stem: &str,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<u64, ConvertError> {
    let bytes = read(input)?;
    let extension = to.extensions()[0];
    guarded(|| {
        let pdf = open(bytes)?;
        let count = pdf.pages().len();
        check_pages(count)?;

        let (settings, seen) = watched();
        let scale = dpi.unwrap_or(DEFAULT_DPI) as f32 / 72.0;
        let cache = RenderCache::new();
        let width = count.to_string().len();
        let mut total = 0;

        for (index, page) in pdf.pages().iter().enumerate() {
            cancel.check()?;
            let number = index + 1;
            check_page(page, number, &seen)?;
            let (w, h) = page.render_dimensions();
            let (w, h) = (f64::from(w * scale), f64::from(h * scale));
            if w * h > MAX_PAGE_PIXELS || w > 32_000.0 || h > 32_000.0 {
                return Err(limit(tr!(
                    "halaman {number} terlalu besar untuk dpi ini; turunkan dpi",
                    "page {number} is too large at this DPI; lower the DPI"
                )));
            }
            if w < 1.0 || h < 1.0 {
                return Err(limit(tr!(
                    "halaman {number} terlalu kecil untuk dpi ini; naikkan dpi",
                    "page {number} is too small at this DPI; raise the DPI"
                )));
            }
            let pixmap = hayro::render(
                page,
                &cache,
                &settings,
                &RenderSettings::default(),
                &PixmapSettings {
                    x_scale: scale,
                    y_scale: scale,
                    bg_color: WHITE,
                },
            );
            // Latarnya putih penuh, jadi alpha bisa dibuang.
            let rgb: Vec<u8> = pixmap
                .data_as_u8_slice()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            let image = RgbImage::from_raw(pixmap.width().into(), pixmap.height().into(), rgb)
                .ok_or_else(|| internal("ukuran hasil render tidak cocok"))?;

            let path = dir.join(format!("{stem}-{number:0width$}.{extension}"));
            let mut file = File::create_new(&path)?;
            let written = if to == Format::Jpeg {
                JpegEncoder::new_with_quality(&mut file, quality.unwrap_or(85)).encode_image(&image)
            } else {
                PngEncoder::new(&mut file).write_image(
                    &image,
                    image.width(),
                    image.height(),
                    ColorType::Rgb8.into(),
                )
            };
            written.map_err(internal)?;
            file.sync_all()?;
            total += file.metadata()?.len();
            picture::verify(&path, to, cancel)?;
            cancel.report(number as f64 / count as f64);
        }

        report(&seen, true, warnings);
        Ok(total)
    })
}

/// Satu huruf (atau ligatur) di halaman, dalam koordinat halaman dengan y ke bawah.
struct Letter {
    text: String,
    start: kurbo::Point,
    end: kurbo::Point,
    size: f64,
}

/// Perangkat `hayro` yang hanya mencatat huruf.
#[derive(Default)]
struct Letters {
    found: Vec<Letter>,
    unreadable: usize,
    /// Posisi huruf yang sudah dicatat: teks isi-dan-garis atau bayangan digambar dua kali.
    places: HashSet<(i64, i64, String)>,
    full: bool,
}

const MAX_LETTERS_PER_PAGE: usize = 500_000;

impl<'a> Device<'a> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => {
                    self.unreadable += 1;
                    continue;
                }
            };
            let advance = match &**glyph {
                Glyph::Outline(g) => g.advance_width(),
                Glyph::Type3(g) => g.advance_width(),
            };
            // Ruang glyph memakai 1000 satuan per em.
            let place = props.transform * glyph.transform();
            let start = place * kurbo::Point::ZERO;
            if self.found.len() >= MAX_LETTERS_PER_PAGE {
                self.full = true;
                return;
            }
            let at = (
                (start.x * 2.0).round() as i64,
                (start.y * 2.0).round() as i64,
            );
            if !self.places.insert((at.0, at.1, text.clone())) {
                continue;
            }
            let end = place * kurbo::Point::new(f64::from(advance.unwrap_or(500.0)), 0.0);
            let size = (place * kurbo::Point::new(0.0, 1000.0) - start).hypot();
            self.found.push(Letter {
                text,
                start,
                end,
                size,
            });
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: PdfImage<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Menyusun huruf jadi baris mengikuti urutan di file. Kolom dan tabel tidak dipulihkan.
fn join(letters: &[Letter]) -> String {
    let mut out = String::new();
    let mut last: Option<&Letter> = None;
    for letter in letters {
        if let Some(last) = last {
            // Jarak diukur searah dan tegak lurus baris sebelumnya, supaya teks miring juga bisa.
            let along = last.end - last.start;
            let along = if along.hypot() > 0.0 {
                along / along.hypot()
            } else {
                kurbo::Vec2::new(1.0, 0.0)
            };
            let step = letter.start - last.end;
            let gap = step.dot(along);
            let drop = step.cross(along).abs();
            let size = last.size.max(letter.size);
            if drop > size * 0.5 {
                out.truncate(out.trim_end_matches(' ').len());
                out.push('\n');
                if drop > size * 1.9 {
                    out.push('\n');
                }
            } else if (gap > size * 0.15 || gap < -size)
                && !out.ends_with([' ', '\n'])
                && !letter.text.starts_with(' ')
            {
                out.push(' ');
            }
        }
        out.push_str(&letter.text);
        last = Some(letter);
    }
    out
}

pub(crate) fn to_text(
    input: &Path,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<String, ConvertError> {
    let bytes = read(input)?;
    guarded(|| {
        let pdf = open(bytes)?;
        let count = pdf.pages().len();
        if count > MAX_TEXT_PAGES {
            return Err(limit(tr!(
                "maksimum {MAX_TEXT_PAGES} halaman, file ini {count}",
                "the limit is {MAX_TEXT_PAGES} pages, this file has {count}"
            )));
        }
        let cache = InterpreterCache::new();
        let (settings, seen) = watched();
        let mut out = String::new();
        let (mut empty, mut unreadable) = (0, 0);
        for (index, page) in pdf.pages().iter().enumerate() {
            cancel.check()?;
            check_page(page, index + 1, &seen)?;
            let (w, h) = page.render_dimensions();
            let area = kurbo::Rect::new(0.0, 0.0, w.into(), h.into());
            let start = page.initial_transform(true).to_kurbo();
            let mut context = Context::new(start, area, &cache, page.xref(), settings.clone());
            let mut letters = Letters::default();
            interpret_page(page, &mut context, &mut letters);
            unreadable += letters.unreadable;
            if letters.full {
                let number = index + 1;
                return Err(limit(tr!(
                    "halaman {number} berisi terlalu banyak huruf",
                    "page {number} has too many characters"
                )));
            }

            let text = join(&letters.found);
            let text = text.trim();
            if text.is_empty() {
                empty += 1;
            } else {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                out.push_str(text);
            }
            if out.len() > 64 << 20 {
                return Err(limit(tr!(
                    "teksnya lebih dari 64 MB",
                    "the text is over 64 MB"
                )));
            }
            cancel.report((index + 1) as f64 / count as f64);
        }

        if out.is_empty() && unreadable > 0 {
            return Err(ConvertError::new(
                ErrorCode::UnsupportedStructure,
                tr!(
                    "huruf di PDF ini tidak bisa dipetakan ke teks",
                    "the characters in this PDF cannot be mapped to text"
                ),
            ));
        }
        if out.is_empty() {
            return Err(ConvertError::new(
                ErrorCode::UnsupportedStructure,
                tr!(
                    "PDF ini tidak punya teks yang bisa dibaca, mungkin hasil scan; OCR belum ada",
                    "this PDF has no readable text, it may be a scan; OCR is not available yet"
                ),
            ));
        }
        if empty > 0 {
            warnings.push(tr!(
                "{empty} dari {count} halaman tidak punya teks",
                "{empty} of {count} pages have no text"
            ));
        }
        if unreadable > 0 {
            warnings.push(tr!(
                "{unreadable} huruf tidak bisa dibaca dan tidak ikut",
                "{unreadable} characters could not be read and were left out"
            ));
        }
        // Urutan huruf di file Arab dan Ibrani biasanya urutan tampil, bukan urutan baca.
        if out.chars().any(|c| {
            matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
        }) {
            warnings.push(tr!(
                "teks kanan-ke-kiri bisa terbalik urutannya",
                "right-to-left text may come out in reverse order"
            ));
        }
        report(&seen, false, warnings);
        out.push('\n');
        Ok(out)
    })
}

#[derive(Clone, Hash)]
struct Pixels {
    color: Arc<Vec<u8>>,
    alpha: Option<Arc<Vec<u8>>>,
    icc: Option<Arc<Vec<u8>>>,
    size: (u32, u32),
    gray: bool,
}

impl CustomImage for Pixels {
    fn color_channel(&self) -> &[u8] {
        &self.color
    }
    fn alpha_channel(&self) -> Option<&[u8]> {
        self.alpha.as_deref().map(Vec::as_slice)
    }
    fn bits_per_component(&self) -> BitsPerComponent {
        BitsPerComponent::Eight
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn icc_profile(&self) -> Option<&[u8]> {
        self.icc.as_deref().map(Vec::as_slice)
    }
    fn color_space(&self) -> ImageColorspace {
        if self.gray {
            ImageColorspace::Luma
        } else {
            ImageColorspace::Rgb
        }
    }
}

fn pixels(image: DynamicImage, icc: Option<Vec<u8>>) -> Pixels {
    let size = (image.width(), image.height());
    let gray = !image.color().has_color();
    let has_alpha = image.color().has_alpha();
    let (color, alpha) = match (gray, has_alpha) {
        (true, false) => (image.into_luma8().into_raw(), None),
        (false, false) => (image.into_rgb8().into_raw(), None),
        (true, true) => {
            let raw = image.into_luma_alpha8().into_raw();
            let (c, a) = raw.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).unzip();
            (c, Some(a))
        }
        (false, true) => {
            let raw = image.into_rgba8().into_raw();
            let color = raw
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            let alpha = raw.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            (color, Some(alpha))
        }
    };
    let expected: &[u8] = if gray { b"GRAY" } else { b"RGB " };
    Pixels {
        color: Arc::new(color),
        alpha: alpha.map(Arc::new),
        icc: icc
            .filter(|p| p.get(16..20) == Some(expected))
            .map(Arc::new),
        size,
        gray,
    }
}

/// JPEG tanpa EXIF, komentar, dan data tempelan sesudah gambar (bisa memuat lokasi GPS).
/// Data gambarnya disalin apa adanya, jadi tidak ada penurunan kualitas.
fn strip_jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = data.get(..2).filter(|h| *h == [0xFF, 0xD8])?.to_vec();
    let mut i = 2;
    loop {
        if *data.get(i)? != 0xFF {
            return None;
        }
        let marker = *data.get(i + 1)?;
        match marker {
            0xFF => i += 1,
            0xD9 => {
                out.extend_from_slice(&[0xFF, 0xD9]);
                return Some(out);
            }
            0x01 | 0xD0..=0xD8 => {
                out.extend_from_slice(&[0xFF, marker]);
                i += 2;
            }
            _ => {
                let length =
                    usize::from(u16::from_be_bytes([*data.get(i + 2)?, *data.get(i + 3)?]));
                let segment = data.get(i..i + 2 + length)?;
                // Header JFIF ditulis ulang tanpa thumbnail, yang bisa masih memuat gambar sebelum dipotong.
                if marker == 0xE0
                    && segment.get(4..9) == Some(b"JFIF\0")
                    && let Some(header) = segment.get(4..16)
                {
                    out.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
                    out.extend_from_slice(header);
                    out.extend_from_slice(&[0, 0]);
                }
                let keep = match marker {
                    0xE2 => segment.get(4..16) == Some(b"ICC_PROFILE\0"),
                    0xEE => segment.get(4..9) == Some(b"Adobe"),
                    0xE0..=0xEF | 0xFE => false,
                    _ => true,
                };
                if keep {
                    out.extend_from_slice(segment);
                }
                i += 2 + length;
                if marker == 0xDA {
                    // Data scan berakhir di marker berikutnya; FF00 dan RSTn bagian dari data.
                    let start = i;
                    while !matches!((*data.get(i)?, *data.get(i + 1)?), (0xFF, m) if m != 0 && !(0xD0..=0xD7).contains(&m))
                    {
                        i += 1;
                    }
                    out.extend_from_slice(&data[start..i]);
                }
            }
        }
    }
}

fn read_jpeg(path: &Path) -> Result<Vec<u8>, ConvertError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(limit(tr!(
            "file JPEG maksimum 256 MB",
            "JPEG files are limited to 256 MB"
        )));
    }
    Ok(bytes)
}

struct Picture {
    image: Image,
    size: (u32, u32),
    orientation: Orientation,
    pixel_bytes: usize,
}

fn load_picture(
    path: &Path,
    format: Format,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<Picture, ConvertError> {
    if picture::is_animated(path, format)? {
        warnings.push(tr!(
            "gambar animasi: hanya satu frame yang dikonversi",
            "animated image: only one frame was converted"
        ));
    }
    if format == Format::Jpeg {
        // Dibuka penuh dulu supaya file terpotong tidak lolos, dan batas ukurannya berlaku.
        picture::decode(path, format, cancel)?;
        let reader = ImageReader::open(path)?.into_inner();
        let mut decoder = JpegDecoder::new(reader).map_err(|e| corrupt(e.to_string()))?;
        let orientation = decoder.orientation().map_err(|e| corrupt(e.to_string()))?;
        let size = decoder.dimensions();
        let original = decoder.original_color_type();
        if original == image::ExtendedColorType::Cmyk8 {
            warnings.push(tr!(
                "warna CMYK diubah ke RGB",
                "CMYK colors were converted to RGB"
            ));
        }
        // CMYK butuh penanganan sendiri di PDF; lewat jalur piksel saja (jadi RGB).
        if matches!(
            original,
            image::ExtendedColorType::L8 | image::ExtendedColorType::Rgb8
        ) && let Some(clean) = strip_jpeg(&read_jpeg(path)?)
        {
            // Byte JPEG disimpan sampai PDF selesai, jadi ikut dihitung.
            let pixel_bytes = clean.len();
            if let Ok(image) = Image::from_jpeg(Data::from(clean), true) {
                return Ok(Picture {
                    image,
                    size,
                    orientation,
                    pixel_bytes,
                });
            }
        }
    }
    let picture::Decoded { image, icc } = picture::decode(path, format, cancel)?;
    if image.color().bytes_per_pixel() / image.color().channel_count() > 1 {
        warnings.push(tr!(
            "kedalaman warna turun ke 8-bit",
            "color depth reduced to 8-bit"
        ));
    }
    let had_profile = icc.is_some();
    let data = pixels(image, icc);
    if had_profile && data.icc.is_none() {
        warnings.push(tr!(
            "profil warna gambar tidak cocok dan dibuang",
            "the image color profile does not match and was dropped"
        ));
    }
    let size = data.size;
    let pixel_bytes = data.color.len() + data.alpha.as_ref().map_or(0, |a| a.len());
    Ok(Picture {
        image: Image::from_custom(data, true).map_err(internal)?,
        size,
        // `decode` sudah menerapkan rotasinya ke piksel.
        orientation: Orientation::NoTransforms,
        pixel_bytes,
    })
}

/// Ukuran halaman (sisi terpanjang setara A4), ukuran gambar sebelum diputar, dan matriksnya.
fn placement(size: (u32, u32), orientation: Orientation) -> Option<(Size, Size, Transform)> {
    use Orientation as O;
    let scale = A4.1 / size.0.max(size.1) as f32;
    let (w, h) = (size.0 as f32 * scale, size.1 as f32 * scale);
    let turned = matches!(
        orientation,
        O::Rotate90 | O::Rotate270 | O::Rotate90FlipH | O::Rotate270FlipH
    );
    let page = if turned { (h, w) } else { (w, h) };
    let [sx, ky, kx, sy, tx, ty] = match orientation {
        O::NoTransforms => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        O::FlipHorizontal => [-1.0, 0.0, 0.0, 1.0, w, 0.0],
        O::Rotate180 => [-1.0, 0.0, 0.0, -1.0, w, h],
        O::FlipVertical => [1.0, 0.0, 0.0, -1.0, 0.0, h],
        O::Rotate90FlipH => [0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
        O::Rotate90 => [0.0, 1.0, -1.0, 0.0, h, 0.0],
        O::Rotate270FlipH => [0.0, -1.0, -1.0, 0.0, h, w],
        O::Rotate270 => [0.0, -1.0, 1.0, 0.0, 0.0, w],
    };
    Some((
        Size::from_wh(page.0, page.1)?,
        Size::from_wh(w, h)?,
        Transform::from_row(sx, ky, kx, sy, tx, ty),
    ))
}

/// Batas isi gambar yang dikumpulkan untuk satu PDF.
pub(crate) fn check_size(bytes: u64) -> Result<(), ConvertError> {
    if bytes > MAX_PIXEL_BYTES as u64 {
        return Err(limit(tr!(
            "gambarnya terlalu besar untuk satu PDF; kurangi jumlahnya",
            "the images are too large for one PDF; use fewer of them"
        )));
    }
    Ok(())
}

/// Satu halaman per gambar, sesuai urutan `inputs`.
pub(crate) fn from_images(
    inputs: &[(PathBuf, Format)],
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<Vec<u8>, ConvertError> {
    check_pages(inputs.len())?;
    let mut document = Document::new();
    let mut held = 0;
    for (index, (path, format)) in inputs.iter().enumerate() {
        cancel.check()?;
        let picture = load_picture(path, *format, cancel, warnings)?;
        held += picture.pixel_bytes;
        check_size(held as u64)?;
        let (page_size, image_size, transform) = placement(picture.size, picture.orientation)
            .ok_or_else(|| corrupt(tr!("ukuran gambar tidak sah", "invalid image size")))?;
        let mut page = document.start_page_with(PageSettings::new(page_size));
        let mut surface = page.surface();
        surface.push_transform(&transform);
        surface.draw_image(picture.image, image_size);
        surface.pop();
        surface.finish();
        page.finish();
        cancel.report((index + 1) as f64 / inputs.len() as f64 * 0.9);
    }
    document.finish().map_err(|e| internal(format!("{e:?}")))
}

struct Block {
    text: String,
    size: f32,
    indent: f32,
}

impl Block {
    fn body(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            size: BODY,
            indent: 0.0,
        }
    }
}

fn markdown_blocks(source: &str, warnings: &mut Vec<String>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut size = BODY;
    let (mut code, mut images, mut styled, mut html) = (false, false, false, false);
    let mut links: Vec<(String, usize)> = Vec::new();
    let mut quotes = 0usize;

    let flush = |blocks: &mut Vec<Block>, text: &mut String, size: f32, indent: f32| {
        for line in text.trim_end_matches('\n').split('\n') {
            if !text.is_empty() {
                blocks.push(Block {
                    text: line.to_owned(),
                    size,
                    indent,
                });
            }
        }
        text.clear();
    };
    let indent = |lists: &[Option<u64>]| 18.0 * lists.len().min(6) as f32;
    let gap = |blocks: &mut Vec<Block>| {
        if blocks.last().is_some_and(|b| !b.text.is_empty()) {
            blocks.push(Block::body(""));
        }
    };

    for event in text::parse(source) {
        match event {
            Event::Text(s) | Event::Code(s) => text.push_str(&s),
            Event::Html(s) | Event::InlineHtml(s) => {
                html = true;
                text.push_str(&s);
            }
            Event::SoftBreak => text.push(' '),
            Event::HardBreak => text.push('\n'),
            Event::TaskListMarker(done) => text.push_str(if done { "[x] " } else { "[ ] " }),
            Event::Rule => {
                gap(&mut blocks);
                blocks.push(Block::body("----------"));
                gap(&mut blocks);
            }
            Event::Start(Tag::Heading { level, .. }) => {
                size = match level as u8 {
                    1 => 22.0,
                    2 => 17.0,
                    3 => 14.0,
                    _ => 12.0,
                };
            }
            Event::End(TagEnd::Heading(_)) => {
                flush(&mut blocks, &mut text, size, 0.0);
                size = BODY;
                gap(&mut blocks);
            }
            Event::Start(Tag::Strong | Tag::Emphasis) => styled = true,
            // Penandanya dipertahankan: tanpa itu arti teksnya bisa berubah.
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough) => {
                text.push_str("~~");
            }
            Event::Start(Tag::BlockQuote(_)) => quotes += 1,
            Event::End(TagEnd::BlockQuote(_)) => quotes = quotes.saturating_sub(1),
            Event::Start(Tag::Paragraph) if quotes > 0 => text.push_str("> "),
            Event::Start(Tag::Link { dest_url, .. }) => {
                links.push((dest_url.into_string(), text.len()));
            }
            Event::End(TagEnd::Link) => {
                if let Some((url, start)) = links.pop()
                    && !url.is_empty()
                    && text.get(start..) != Some(url.as_str())
                {
                    text.push_str(&format!(" ({url})"));
                }
            }
            Event::Start(Tag::List(first)) => {
                flush(&mut blocks, &mut text, BODY, indent(&lists));
                lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                if lists.is_empty() {
                    gap(&mut blocks);
                }
            }
            Event::Start(Tag::Item) => match lists.last_mut() {
                Some(Some(n)) => {
                    text.push_str(&format!("{n}. "));
                    *n += 1;
                }
                _ => text.push_str("• "),
            },
            Event::End(TagEnd::Item) => flush(&mut blocks, &mut text, BODY, indent(&lists)),
            Event::Start(Tag::CodeBlock(_)) => {
                flush(&mut blocks, &mut text, BODY, indent(&lists));
                code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                flush(&mut blocks, &mut text, 10.0, indent(&lists) + 18.0);
                gap(&mut blocks);
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                images = true;
                text.push_str(&format!("[{dest_url}] "));
            }
            Event::End(TagEnd::TableCell) => text.push_str("  |  "),
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                text.truncate(text.trim_end_matches([' ', '|']).len());
                flush(&mut blocks, &mut text, BODY, indent(&lists));
            }
            Event::End(TagEnd::Paragraph | TagEnd::HtmlBlock) => {
                flush(&mut blocks, &mut text, BODY, indent(&lists));
                if lists.is_empty() {
                    gap(&mut blocks);
                }
            }
            Event::End(TagEnd::Table) => gap(&mut blocks),
            _ => {}
        }
    }
    flush(&mut blocks, &mut text, BODY, 0.0);

    if images {
        warnings.push(tr!(
            "gambar tidak ikut, hanya alamatnya",
            "images are not included, only their addresses"
        ));
    }
    if styled {
        warnings.push(tr!(
            "huruf tebal dan miring jadi huruf biasa",
            "bold and italic text becomes regular"
        ));
    }
    if code {
        warnings.push(tr!(
            "blok kode memakai huruf proporsional, jadi perataannya bisa bergeser",
            "code blocks use a proportional font, so alignment may shift"
        ));
    }
    if html {
        warnings.push(tr!(
            "HTML di dalam Markdown ditampilkan sebagai teks",
            "HTML inside the Markdown is shown as text"
        ));
    }
    blocks
}

fn check_glyphs(face: &rustybuzz::Face, blocks: &[Block]) -> Result<(), ConvertError> {
    let missing: BTreeSet<char> = blocks
        .iter()
        .flat_map(|b| b.text.chars())
        .filter(|c| face.glyph_index(*c).is_none())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let sample: String = missing.iter().take(8).collect();
    Err(ConvertError::new(
        ErrorCode::UnsupportedStructure,
        tr!(
            "ada karakter yang tidak ada di font PDF: {sample}",
            "some characters are not in the PDF font: {sample}"
        ),
    ))
}

fn width(face: &rustybuzz::Face, text: &str, size: f32) -> f32 {
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    let advance: i32 = rustybuzz::shape(face, &[], buffer)
        .glyph_positions()
        .iter()
        .map(|p| p.x_advance)
        .sum();
    advance as f32 * size / face.units_per_em() as f32
}

/// Memecah satu baris di batas kata; kata yang lebih lebar dari halaman dipecah per huruf.
fn wrap(face: &rustybuzz::Face, text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0.0;
    let scale = size / face.units_per_em() as f32;
    for word in text.split_inclusive(' ') {
        // Kata sepanjang ini pasti tidak muat; membentuknya sekaligus bisa sangat lama.
        let huge = word.len() > 2000;
        let need = if huge {
            f32::INFINITY
        } else {
            width(face, word, size)
        };
        if !huge && used + width(face, word.trim_end(), size) <= room {
            line.push_str(word);
            used += need;
            continue;
        }
        if !line.is_empty() {
            lines.push(line.trim_end().to_owned());
            line.clear();
            used = 0.0;
        }
        if need <= room {
            line.push_str(word);
            used = need;
            continue;
        }
        for c in word.chars() {
            let advance = face
                .glyph_index(c)
                .and_then(|g| face.glyph_hor_advance(g))
                .map_or(0.0, |a| f32::from(a) * scale);
            if used + advance > room && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            line.push(c);
            used += advance;
        }
    }
    lines.push(line.trim_end().to_owned());
    lines
}

pub(crate) fn from_text(
    source: &str,
    markdown: bool,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<(Vec<u8>, usize), ConvertError> {
    if source.len() > MAX_TEXT_BYTES {
        return Err(limit(tr!(
            "teks untuk PDF maksimum 10 MB",
            "text turned into a PDF is limited to 10 MB"
        )));
    }
    // CR saja juga ganti baris; form feed dianggap ganti baris; BOM dibuang.
    let source = source
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace(['\r', '\u{c}'], "\n");
    let mut blocks: Vec<Block> = if markdown {
        markdown_blocks(&source, warnings)
    } else {
        source.lines().map(Block::body).collect()
    };
    let mut dropped = false;
    for block in &mut blocks {
        block.text = block.text.replace('\t', "    ");
        if block.text.contains(char::is_control) {
            block.text.retain(|c| !c.is_control());
            dropped = true;
        }
    }
    if dropped {
        warnings.push(tr!(
            "karakter kontrol dibuang",
            "control characters were removed"
        ));
    }
    let face = rustybuzz::Face::from_slice(FONT, 0).ok_or_else(|| internal("font rusak"))?;
    let font = Font::new(Data::from(FONT), 0).ok_or_else(|| internal("font rusak"))?;
    check_glyphs(&face, &blocks)?;
    let page_size = Size::from_wh(A4.0, A4.1).ok_or_else(|| internal("ukuran halaman"))?;

    // Tiap baris: teks, ukuran huruf, dan posisinya.
    let mut pages: Vec<Vec<(String, f32, Point)>> = vec![Vec::new()];
    let mut y = MARGIN;
    for (index, block) in blocks.iter().enumerate() {
        cancel.check()?;
        let room = A4.0 - 2.0 * MARGIN - block.indent;
        for line in wrap(&face, &block.text, block.size, room) {
            let height = block.size * 1.45;
            if y + height > A4.1 - MARGIN {
                if pages.len() >= MAX_TEXT_PAGES {
                    return Err(limit(tr!(
                        "hasilnya lebih dari {MAX_TEXT_PAGES} halaman",
                        "the result would be over {MAX_TEXT_PAGES} pages"
                    )));
                }
                pages.push(Vec::new());
                y = MARGIN;
            }
            y += height;
            if !line.is_empty()
                && let Some(page) = pages.last_mut()
            {
                let start = Point::from_xy(MARGIN + block.indent, y);
                page.push((line, block.size, start));
            }
        }
        cancel.report((index + 1) as f64 / blocks.len() as f64 * 0.9);
    }

    let mut document = Document::new();
    let count = pages.len();
    for lines in pages {
        cancel.check()?;
        let mut page = document.start_page_with(PageSettings::new(page_size));
        let mut surface = page.surface();
        for (line, size, start) in lines {
            surface.draw_text(start, font.clone(), size, &line, false, TextDirection::Auto);
        }
        surface.finish();
        page.finish();
    }
    let bytes = document.finish().map_err(|e| internal(format!("{e:?}")))?;
    Ok((bytes, count))
}

/// Menulis PDF, lalu membukanya lagi untuk memastikan jumlah halamannya benar.
pub(crate) fn save(file: &mut File, bytes: Vec<u8>, pages: usize) -> Result<(), ConvertError> {
    file.write_all(&bytes)?;
    file.sync_all()?;
    let invalid = || {
        ConvertError::new(
            ErrorCode::OutputInvalid,
            tr!(
                "PDF hasil tidak bisa dibuka lagi",
                "the resulting PDF could not be reopened"
            ),
        )
    };
    let found = guarded(|| Ok(open(bytes)?.pages().len())).map_err(|_| invalid())?;
    if found != pages {
        return Err(invalid());
    }
    Ok(())
}

/// "hal2" sebelum "hal10": deretan angka dibandingkan sebagai angka.
pub(crate) fn natural_order(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> impl Iterator<Item = (u8, usize, String)> + '_ {
        let mut rest = s;
        std::iter::from_fn(move || {
            let digit = rest.chars().next()?.is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digit)
                .unwrap_or(rest.len());
            let (head, tail) = rest.split_at(end);
            rest = tail;
            Some(if digit {
                let number = head.trim_start_matches('0');
                (0, number.len(), number.to_owned())
            } else {
                (1, 0, head.to_lowercase())
            })
        })
    }
    chunks(a).cmp(chunks(b)).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut names = ["hal10.png", "hal2.png", "Hal1.png", "a.png"];
        names.sort_by(|a, b| natural_order(a, b));
        assert_eq!(names, ["a.png", "Hal1.png", "hal2.png", "hal10.png"]);
    }

    #[test]
    fn stripping_a_jpeg_drops_metadata_and_trailing_data() {
        let mut plain = Vec::new();
        JpegEncoder::new(&mut plain)
            .encode_image(&RgbImage::new(8, 8))
            .unwrap();
        let exif = b"\xFF\xE1\x00\x0AExif\0\0GP";
        let mut tagged = plain[..2].to_vec();
        tagged.extend_from_slice(exif);
        tagged.extend_from_slice(&plain[2..]);
        tagged.extend_from_slice(b"trailing secret");
        assert_eq!(strip_jpeg(&tagged), strip_jpeg(&plain));
        assert!(
            !strip_jpeg(&tagged)
                .unwrap()
                .windows(4)
                .any(|w| w == b"Exif")
        );
        assert_eq!(strip_jpeg(&plain[..plain.len() - 2]), None);

        // Thumbnail 1x1 di dalam header JFIF ikut dibuang.
        let mut thumb = plain[..2].to_vec();
        thumb.extend_from_slice(b"\xFF\xE0\x00\x13JFIF\0\x01\x02\0\0\x01\0\x01\x01\x01RGB");
        thumb.extend_from_slice(&[0xFF, 0xD9]);
        let clean = strip_jpeg(&thumb).unwrap();
        assert!(!clean.windows(3).any(|w| w == b"RGB"));
        assert_eq!(clean.len(), 2 + 18 + 2);
    }
}
