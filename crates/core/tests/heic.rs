//! HEIC di macOS. File ujinya dibuat `sips` saat tes, dengan encoder HEVC Apple.
#![cfg(target_os = "macos")]

use std::{fs, path::Path, process::Command};

use convertergue_core::{
    CancelToken, ConvertError, ErrorCode, Format, Options, Outcome, PackRequest, Request, convert,
    detect, pack,
};
use image::{ImageReader, Rgb, RgbImage, codecs::jpeg::JpegEncoder};
use tempfile::TempDir;

const COLORS: [[u8; 3]; 4] = [[220, 20, 20], [20, 180, 20], [20, 20, 220], [230, 200, 20]];

fn run(input: &Path, target: Format, options: Options) -> Result<Outcome, ConvertError> {
    convert(
        &Request {
            input: input.to_owned(),
            output_dir: None,
            target,
            options,
            rename_on_conflict: true,
            media: None,
        },
        &CancelToken::default(),
    )
}

fn sips(args: &[&str], input: &Path, output: &Path) {
    let status = Command::new("/usr/bin/sips")
        .args(args)
        .arg(input)
        .arg("--out")
        .arg(output)
        .output()
        .unwrap()
        .status;
    assert!(status.success());
}

/// Empat kuadran, tidak persegi, lewat JPEG dengan orientasi EXIF tertentu, lalu jadi HEIC.
fn heic(dir: &TempDir, name: &str, orientation: u8) -> std::path::PathBuf {
    let image = RgbImage::from_fn(640, 480, |x, y| {
        Rgb(COLORS[usize::from(x >= 320) + 2 * usize::from(y >= 240)])
    });
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&image)
        .unwrap();
    let mut tagged = jpeg[..2].to_vec();
    tagged.extend_from_slice(
        b"\xFF\xE1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0",
    );
    tagged.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0]);
    tagged.extend_from_slice(&jpeg[2..]);
    let source = dir.path().join("asal.jpg");
    fs::write(&source, tagged).unwrap();
    let target = dir.path().join(name);
    sips(&["-s", "format", "heic"], &source, &target);
    fs::remove_file(source).unwrap();
    target
}

/// Warna di tengah tiap kuadran, dibulatkan ke warna terdekat.
fn corners(path: &Path) -> (u32, u32, [usize; 4]) {
    let image = ImageReader::open(path)
        .unwrap()
        .decode()
        .unwrap()
        .into_rgb8();
    let (w, h) = image.dimensions();
    let found = [(1, 1), (3, 1), (1, 3), (3, 3)].map(|(x, y)| {
        let pixel = image.get_pixel(w * x / 4, h * y / 4).0;
        (0..4)
            .min_by_key(|&i| {
                (0..3)
                    .map(|c| u32::from(pixel[c].abs_diff(COLORS[i][c])))
                    .sum::<u32>()
            })
            .unwrap()
    });
    (w, h, found)
}

#[test]
fn heic_becomes_images_the_right_way_up() {
    let dir = TempDir::new().unwrap();
    let plain = heic(&dir, "foto.heic", 1);
    assert_eq!(detect(&plain).unwrap().format, Format::Heic);
    for target in [Format::Jpeg, Format::Png, Format::Webp, Format::Bmp] {
        let out = run(&plain, target, Options::default()).unwrap().output;
        assert_eq!(corners(&out), (640, 480, [0, 1, 2, 3]), "{target:?}");
    }

    // Orientasi 6: diputar 90 derajat searah jarum jam.
    let turned = heic(&dir, "miring.heic", 6);
    let out = run(&turned, Format::Jpeg, Options::default())
        .unwrap()
        .output;
    assert_eq!(corners(&out), (480, 640, [2, 0, 3, 1]));
    assert!(!fs::read(&out).unwrap().windows(4).any(|w| w == b"Exif"));

    let small = Options {
        width: Some(320),
        ..Options::default()
    };
    let out = run(&plain, Format::Jpeg, small).unwrap().output;
    assert_eq!(corners(&out).0, 320);
}

#[test]
fn heic_becomes_pdf_alone_and_combined() {
    let dir = TempDir::new().unwrap();
    let first = heic(&dir, "a.heic", 1);
    let second = heic(&dir, "b.heic", 6);
    let single = run(&first, Format::Pdf, Options::default()).unwrap();
    let pages = run(&single.output, Format::Png, Options::default())
        .unwrap()
        .output;
    assert_eq!(corners(&pages.join("a-1.png")).2, [0, 1, 2, 3]);

    let both = pack(
        &PackRequest {
            inputs: vec![first, second.clone()],
            output_dir: None,
            name: None,
            target: Format::Pdf,
            rename_on_conflict: true,
        },
        &CancelToken::default(),
    )
    .unwrap();
    let pages = run(&both.output, Format::Png, Options::default())
        .unwrap()
        .output;
    assert_eq!(fs::read_dir(pages).unwrap().count(), 2);
    assert!(both.input_bytes > 0);

    // Foto yang diputar tetap tegak di dalam PDF.
    let turned = run(&second, Format::Pdf, Options::default())
        .unwrap()
        .output;
    let pages = run(&turned, Format::Png, Options::default())
        .unwrap()
        .output;
    let (w, h, found) = corners(&pages.join("b-1.png"));
    assert!(h > w);
    assert_eq!(found, [2, 0, 3, 1]);
}

#[test]
fn transparent_heic_does_not_turn_black_in_pdf() {
    let dir = TempDir::new().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_fn(64, 64, |x, _| {
        image::Rgba([200, 30, 30, if x < 32 { 0 } else { 255 }])
    })
    .save(&png)
    .unwrap();
    let source = dir.path().join("tembus.heic");
    sips(&["-s", "format", "heic"], &png, &source);
    let pdf = run(&source, Format::Pdf, Options::default())
        .unwrap()
        .output;
    let pages = run(&pdf, Format::Png, Options::default()).unwrap().output;
    let page = ImageReader::open(pages.join("tembus-1.png"))
        .unwrap()
        .decode()
        .unwrap()
        .into_rgb8();
    let (w, h) = page.dimensions();
    assert!(page.get_pixel(w / 4, h / 2).0.iter().all(|&c| c > 240));
}

#[test]
fn damaged_heic_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let good = heic(&dir, "a.heic", 1);
    let cut = dir.path().join("rusak.heic");
    let bytes = fs::read(&good).unwrap();
    fs::write(&cut, &bytes[..bytes.len() * 2 / 3]).unwrap();
    let error = run(&cut, Format::Jpeg, Options::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::CorruptInput);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn file_name_cannot_fake_the_image_size() {
    let dir = TempDir::new().unwrap();
    let good = heic(&dir, "a.heic", 1);
    let odd = dir
        .path()
        .join("b\npixelWidth: 40000\npixelHeight: 40000\n.heic");
    fs::rename(good, &odd).unwrap();
    // Kalau baris dari nama file yang terbaca, konversi ini ditolak sebagai terlalu besar.
    let out = run(&odd, Format::Jpeg, Options::default()).unwrap().output;
    assert_eq!(corners(&out).0, 640);
}

#[test]
fn combined_pdf_notes_lost_data_and_names_the_damaged_photo() {
    let dir = TempDir::new().unwrap();
    let good = heic(&dir, "a.heic", 1);
    let request = |inputs| PackRequest {
        inputs,
        output_dir: None,
        name: None,
        target: Format::Pdf,
        rename_on_conflict: true,
    };
    let done = pack(&request(vec![good.clone()]), &CancelToken::default()).unwrap();
    assert!(done.warnings.iter().any(|w| w.contains("HEIC")));

    let cut = dir.path().join("rusak.heic");
    let bytes = fs::read(&good).unwrap();
    fs::write(&cut, &bytes[..bytes.len() * 2 / 3]).unwrap();
    let error = pack(&request(vec![good, cut]), &CancelToken::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::CorruptInput);
    assert!(
        error.message.starts_with("rusak.heic: "),
        "{}",
        error.message
    );
}
