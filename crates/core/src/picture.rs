use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    path::Path,
};

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader, Limits, Rgb,
    RgbImage,
    codecs::{
        bmp::BmpEncoder, jpeg::JpegEncoder, png::PngDecoder, png::PngEncoder, webp::WebPDecoder,
        webp::WebPEncoder,
    },
    imageops::{self, FilterType},
};

use crate::{CancelToken, ConvertError, ErrorCode, Format, Options, lang::tr};

const MAX_SIDE: u32 = 32_768;
const MAX_DECODED_BYTES: u64 = 1 << 30;

fn image_format(f: Format) -> Result<ImageFormat, ConvertError> {
    match f {
        Format::Png => Ok(ImageFormat::Png),
        Format::Jpeg => Ok(ImageFormat::Jpeg),
        Format::Webp => Ok(ImageFormat::WebP),
        Format::Bmp => Ok(ImageFormat::Bmp),
        _ => Err(ConvertError::new(
            ErrorCode::InternalError,
            "bukan format gambar",
        )),
    }
}

fn decode_error(e: ImageError) -> ConvertError {
    match e {
        ImageError::Limits(_) => ConvertError::new(
            ErrorCode::LimitExceeded,
            tr!(
                "gambar terlalu besar (maksimum 32768 piksel per sisi dan 1 GB setelah dibuka)",
                "the image is too large (maximum 32768 pixels per side and 1 GB when opened)"
            ),
        ),
        ImageError::Unsupported(u) => {
            ConvertError::new(ErrorCode::UnsupportedFormat, u.to_string())
        }
        ImageError::IoError(io) if io.kind() != std::io::ErrorKind::UnexpectedEof => io.into(),
        other => ConvertError::new(ErrorCode::CorruptInput, other.to_string()),
    }
}

fn encode_error(e: ImageError) -> ConvertError {
    match e {
        ImageError::IoError(io) => io.into(),
        ImageError::Parameter(_) | ImageError::Unsupported(_) => ConvertError::new(
            ErrorCode::LimitExceeded,
            tr!(
                "format tujuan tidak bisa menampung gambar ini: {e}",
                "the target format cannot hold this image: {e}"
            ),
        ),
        other => ConvertError::new(ErrorCode::InternalError, other.to_string()),
    }
}

pub(crate) struct Decoded {
    pub(crate) image: DynamicImage,
    pub(crate) icc: Option<Vec<u8>>,
}

pub(crate) fn decode(
    path: &Path,
    format: Format,
    cancel: &CancelToken,
) -> Result<Decoded, ConvertError> {
    let mut reader = ImageReader::with_format(
        BufReader::new(cancel.guard(File::open(path)?)),
        image_format(format)?,
    );
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    limits
        .reserve(decoder.total_bytes())
        .map_err(decode_error)?;
    let orientation = decoder.orientation().map_err(decode_error)?;
    let icc = decoder.icc_profile().map_err(decode_error)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    // Tag EXIF tidak ikut disalin, jadi rotasinya diterapkan langsung ke piksel.
    image.apply_orientation(orientation);
    Ok(Decoded { image, icc })
}

pub(crate) fn is_animated(path: &Path, format: Format) -> Result<bool, ConvertError> {
    let file = BufReader::new(File::open(path)?);
    match format {
        Format::Webp => Ok(WebPDecoder::new(file)
            .map_err(decode_error)?
            .has_animation()),
        Format::Png => PngDecoder::new(file)
            .and_then(|d| d.is_apng())
            .map_err(decode_error),
        _ => Ok(false),
    }
}

const WALLPAPER_SIDE: u32 = 2560;

/// Gambar latar: dikecilkan ke ukuran layar dan disimpan sebagai JPEG tanpa metadata.
pub(crate) fn wallpaper(path: &Path) -> Result<Vec<u8>, ConvertError> {
    let format = crate::detect(path)?.format;
    if image_format(format).is_err() {
        return Err(ConvertError::new(
            ErrorCode::UnsupportedFormat,
            tr!(
                "latar harus gambar PNG, JPEG, WebP, atau BMP",
                "the background must be a PNG, JPEG, WebP, or BMP image"
            ),
        ));
    }
    let mut image = decode(path, format, &CancelToken::default())?.image;
    if image.width().max(image.height()) > WALLPAPER_SIDE {
        image = image.resize(WALLPAPER_SIDE, WALLPAPER_SIDE, FilterType::Triangle);
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode_image(&flatten(image).into_rgb8())
        .map_err(encode_error)?;
    Ok(jpeg)
}

/// Menempelkan gambar transparan ke latar putih.
fn flatten(image: DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return image;
    }
    let rgba = image.into_rgba8();
    let (w, h) = rgba.dimensions();
    DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |c: u8| {
            let a = u32::from(a);
            ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8
        };
        Rgb([over(r), over(g), over(b)])
    }))
}

fn to_8bit(image: DynamicImage) -> DynamicImage {
    use image::ColorType as C;
    match image.color() {
        C::L8 | C::La8 | C::Rgb8 | C::Rgba8 => image,
        C::L16 => DynamicImage::ImageLuma8(image.into_luma8()),
        C::La16 => DynamicImage::ImageLumaA8(image.into_luma_alpha8()),
        c if c.has_alpha() => DynamicImage::ImageRgba8(image.into_rgba8()),
        _ => DynamicImage::ImageRgb8(image.into_rgb8()),
    }
}

/// Mengecilkan gambar agar muat di batas lebar dan tinggi, dengan proporsi tetap.
fn shrink(image: DynamicImage, options: &Options, warnings: &mut Vec<String>) -> DynamicImage {
    let (w, h) = (image.width(), image.height());
    let ratio = |max: Option<u32>, side: u32| max.map_or(1.0, |m| f64::from(m) / f64::from(side));
    let scale = ratio(options.width, w).min(ratio(options.height, h));
    if scale >= 1.0 {
        warnings.push(tr!(
            "ukuran tetap {w}x{h} karena sudah muat",
            "size kept at {w}x{h} because it already fits"
        ));
        return image;
    }
    let side = |s: u32| ((f64::from(s) * scale).round() as u32).max(1);
    let (w, h) = (side(w), side(h));
    let color = image.color();
    if !color.has_alpha() {
        return image.resize_exact(w, h, FilterType::Lanczos3);
    }
    // Warna dikalikan alpha dulu; kalau tidak, piksel transparan mengotori tepi gambar.
    let mut rgba = image.into_rgba16();
    for p in rgba.pixels_mut() {
        let a = u32::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = ((u32::from(*c) * a + 32_767) / 65_535) as u16;
        }
    }
    let mut rgba = imageops::resize(&rgba, w, h, FilterType::Lanczos3);
    for p in rgba.pixels_mut() {
        let a = u32::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = (u32::from(*c) * 65_535 + a / 2)
                .checked_div(a)
                .map_or(0, |v| v.min(65_535) as u16);
        }
    }
    let rgba = DynamicImage::ImageRgba16(rgba);
    match color {
        image::ColorType::Rgba16 => rgba,
        image::ColorType::La8 => DynamicImage::ImageLumaA8(rgba.into_luma_alpha8()),
        image::ColorType::La16 => DynamicImage::ImageLumaA16(rgba.into_luma_alpha16()),
        _ => DynamicImage::ImageRgba8(rgba.into_rgba8()),
    }
}

pub(crate) fn convert(
    input: &Path,
    from: Format,
    to: Format,
    options: &Options,
    out: &mut File,
    cancel: &CancelToken,
) -> Result<Vec<String>, ConvertError> {
    let mut warnings = Vec::new();
    if is_animated(input, from)? {
        warnings.push(tr!(
            "gambar animasi: hanya satu frame yang dikonversi",
            "animated image: only one frame was converted"
        ));
    }
    let Decoded { mut image, icc } = decode(input, from, cancel)?;
    cancel.check()?;

    if to != Format::Png {
        if image.color().bytes_per_pixel() / image.color().channel_count() > 1 {
            warnings.push(tr!(
                "kedalaman warna turun ke 8-bit",
                "color depth reduced to 8-bit"
            ));
        }
        image = to_8bit(image);
    }
    if matches!(to, Format::Jpeg | Format::Bmp) {
        if image.color().has_alpha() {
            warnings.push(tr!(
                "transparansi diganti latar putih",
                "transparency replaced with a white background"
            ));
        }
        image = flatten(image);
    }
    if options.width.is_some() || options.height.is_some() {
        image = shrink(image, options, &mut warnings);
        cancel.check()?;
    }

    // Profil hanya sah kalau ruang warnanya cocok (JPEG CMYK, misalnya, sudah jadi RGB).
    let expected: &[u8] = if image.color().has_color() {
        b"RGB "
    } else {
        b"GRAY"
    };
    let had_icc = icc.is_some();
    let icc = icc.filter(|p| p.get(16..20) == Some(expected));

    let mut w = BufWriter::new(cancel.guard(out));
    let kept = match to {
        Format::Png => encode(PngEncoder::new(&mut w), &image, icc)?,
        Format::Webp => encode(WebPEncoder::new_lossless(&mut w), &image, icc)?,
        Format::Bmp => encode(BmpEncoder::new(&mut w), &image, icc)?,
        Format::Jpeg => encode(
            JpegEncoder::new_with_quality(&mut w, options.quality.unwrap_or(85)),
            &image,
            icc,
        )?,
        _ => {
            return Err(ConvertError::new(
                ErrorCode::InternalError,
                "tujuan bukan gambar",
            ));
        }
    };
    w.flush()?;
    if had_icc && !kept {
        warnings.push(tr!(
            "profil warna tidak ikut, warna bisa sedikit berbeda",
            "color profile not kept, colors may differ slightly"
        ));
    }
    Ok(warnings)
}

/// Mengembalikan `true` jika profil warna ikut tersimpan.
fn encode(
    mut encoder: impl ImageEncoder,
    image: &DynamicImage,
    icc: Option<Vec<u8>>,
) -> Result<bool, ConvertError> {
    let kept = icc.is_some_and(|p| encoder.set_icc_profile(p).is_ok());
    image.write_with_encoder(encoder).map_err(encode_error)?;
    Ok(kept)
}

/// Membuka ulang hasil secara penuh untuk memastikan file bisa dibaca.
pub(crate) fn verify(
    path: &Path,
    format: Format,
    cancel: &CancelToken,
) -> Result<(), ConvertError> {
    decode(path, format, cancel)
        .map(|_| ())
        .map_err(|e| match e.code {
            ErrorCode::Cancelled => e,
            _ => ConvertError::new(ErrorCode::OutputInvalid, e.message),
        })
}
