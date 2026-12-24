//! PDF: gambar, teks, dan Markdown ke PDF, serta PDF ke gambar dan teks.
//! `fixtures/macos-teks.pdf` dibuat `cupsfilter` macOS; versi berpassword dibuat PDFKit (sandi "rahasia").

use std::{
    fs,
    path::{Path, PathBuf},
};

use convertergue_core::{
    CancelToken, ConvertError, ErrorCode, Format, Options, Outcome, PackRequest, Request, convert,
    detect, pack,
};
use image::{DynamicImage, ImageReader, Rgb, RgbImage, Rgba, RgbaImage, metadata::Orientation};
use tempfile::TempDir;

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

fn to(input: &Path, target: Format) -> Outcome {
    run(input, target, Options::default()).unwrap()
}

fn fixture(dir: &TempDir, name: &str) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let target = dir.path().join(name);
    fs::copy(source, &target).unwrap();
    target
}

fn file(dir: &TempDir, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, content).unwrap();
    path
}

fn load(path: &Path) -> RgbImage {
    ImageReader::open(path)
        .unwrap()
        .decode()
        .unwrap()
        .into_rgb8()
}

/// Halaman PDF digambar lagi; urut nomor halaman.
fn pages(pdf: &Path, options: Options) -> Vec<RgbImage> {
    let folder = run(pdf, Format::Png, options).unwrap().output;
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    names.iter().map(|p| load(p)).collect()
}

const COLORS: [[u8; 3]; 4] = [[220, 20, 20], [20, 180, 20], [20, 20, 220], [230, 200, 20]];

/// Empat kuadran berbeda warna, tidak persegi, supaya putaran dan cermin ketahuan.
fn quadrants() -> RgbImage {
    RgbImage::from_fn(120, 80, |x, y| {
        Rgb(COLORS[usize::from(x >= 60) + 2 * usize::from(y >= 40)])
    })
}

/// Warna di tengah tiap kuadran, dibulatkan ke warna terdekat.
fn corners(image: &RgbImage) -> [usize; 4] {
    let (w, h) = image.dimensions();
    [(1, 1), (3, 1), (1, 3), (3, 3)].map(|(x, y)| {
        let pixel = image.get_pixel(w * x / 4, h * y / 4).0;
        (0..4)
            .min_by_key(|&i| {
                (0..3)
                    .map(|c| u32::from(pixel[c].abs_diff(COLORS[i][c])))
                    .sum::<u32>()
            })
            .unwrap()
    })
}

fn jpeg_with_orientation(image: &RgbImage, value: u8) -> Vec<u8> {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(image)
        .unwrap();
    // APP1 berisi TIFF big-endian dengan satu tag: Orientation.
    let mut exif =
        b"\xFF\xE1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    exif.push(value);
    exif.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&exif);
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[test]
fn every_exif_orientation_shows_the_right_way_up() {
    let source = quadrants();
    for value in 1..=8 {
        let dir = TempDir::new().unwrap();
        let input = file(&dir, "f.jpg", jpeg_with_orientation(&source, value));
        let pdf = to(&input, Format::Pdf).output;

        let mut expected = DynamicImage::ImageRgb8(source.clone());
        expected.apply_orientation(Orientation::from_exif(value).unwrap());
        let expected = expected.into_rgb8();
        let page = &pages(&pdf, Options::default())[0];
        assert_eq!(corners(page), corners(&expected), "orientasi {value}");
        assert_eq!(
            page.width() > page.height(),
            expected.width() > expected.height(),
            "orientasi {value}"
        );
        // EXIF tidak ikut ke dalam PDF.
        let bytes = fs::read(&pdf).unwrap();
        assert!(!bytes.windows(4).any(|w| w == b"Exif"), "orientasi {value}");
    }
}

#[test]
fn each_image_format_becomes_a_one_page_pdf() {
    let dir = TempDir::new().unwrap();
    for name in ["a.png", "b.webp", "c.bmp", "d.jpg"] {
        let input = dir.path().join(name);
        quadrants().save(&input).unwrap();
        let out = to(&input, Format::Pdf);
        assert_eq!(detect(&out.output).unwrap().format, Format::Pdf);
        let page = pages(&out.output, Options::default());
        assert_eq!(page.len(), 1);
        assert_eq!(corners(&page[0]), [0, 1, 2, 3], "{name}");
    }
}

#[test]
fn transparency_stays_transparent_on_a_white_page() {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join("t.png");
    RgbaImage::from_pixel(40, 40, Rgba([255, 0, 0, 0]))
        .save(&input)
        .unwrap();
    let pdf = to(&input, Format::Pdf).output;
    let page = &pages(&pdf, Options::default())[0];
    assert_eq!(
        page.get_pixel(page.width() / 2, page.height() / 2).0,
        [255; 3]
    );
}

#[test]
fn a_folder_of_images_becomes_one_pdf_in_name_order() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("scan");
    fs::create_dir(&folder).unwrap();
    for (name, color) in [("hal10.png", 2), ("hal2.png", 1), ("hal1.png", 0)] {
        RgbImage::from_pixel(30, 30, Rgb(COLORS[color]))
            .save(folder.join(name))
            .unwrap();
    }
    fs::write(folder.join("catatan.txt"), "bukan gambar").unwrap();
    let out = to(&folder, Format::Pdf);
    assert_eq!(out.output, dir.path().join("scan.pdf"));
    assert_eq!(out.warnings.len(), 1);
    let order: Vec<_> = pages(&out.output, Options::default())
        .iter()
        .map(|p| corners(p)[0])
        .collect();
    assert_eq!(order, [0, 1, 2]);
}

#[test]
fn picked_images_keep_their_order_and_other_files_are_refused() {
    let dir = TempDir::new().unwrap();
    let paths: Vec<_> = [("z.png", 3), ("a.png", 0)]
        .into_iter()
        .map(|(name, color)| {
            let path = dir.path().join(name);
            RgbImage::from_pixel(30, 30, Rgb(COLORS[color]))
                .save(&path)
                .unwrap();
            path
        })
        .collect();
    let request = |inputs| PackRequest {
        inputs,
        output_dir: None,
        name: Some("gabung".into()),
        target: Format::Pdf,
        rename_on_conflict: false,
    };
    let out = pack(&request(paths.clone()), &CancelToken::default()).unwrap();
    let order: Vec<_> = pages(&out.output, Options::default())
        .iter()
        .map(|p| corners(p)[0])
        .collect();
    assert_eq!(order, [3, 0]);

    let again = pack(&request(paths.clone()), &CancelToken::default());
    assert_eq!(again.unwrap_err().code, ErrorCode::OutputExists);

    let other = file(&dir, "x.txt", "teks");
    let mixed = [paths, vec![other]].concat();
    let refused = pack(&request(mixed), &CancelToken::default());
    assert_eq!(refused.unwrap_err().code, ErrorCode::UnsupportedFormat);
}

#[test]
fn a_pdf_made_by_macos_becomes_text_and_images() {
    let dir = TempDir::new().unwrap();
    let pdf = fixture(&dir, "macos-teks.pdf");
    let out = to(&pdf, Format::Txt);
    assert_eq!(
        fs::read_to_string(out.output).unwrap(),
        "Laporan ConverterGue\nBaris kedua: kopi, teh, dan susu.\n\nHalaman dua: selesai.\n"
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);

    // Ukuran halaman 612x792 poin; 72 dpi berarti satu piksel per poin.
    let options = Options {
        dpi: Some(72),
        ..Options::default()
    };
    let drawn = pages(&pdf, options);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].dimensions(), (612, 792));
    assert!(drawn[0].pixels().any(|p| p.0[0] < 100), "halaman kosong");

    let jpeg = to(&pdf, Format::Jpeg).output;
    assert!(jpeg.join("macos-teks-2.jpg").is_file());
}

#[test]
fn password_scans_and_damaged_files_are_refused() {
    let dir = TempDir::new().unwrap();
    let locked = fixture(&dir, "macos-password.pdf");
    for target in [Format::Txt, Format::Png] {
        let error = run(&locked, target, Options::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::UnsupportedStructure);
    }

    let image = dir.path().join("scan.png");
    quadrants().save(&image).unwrap();
    let scan = to(&image, Format::Pdf).output;
    let error = run(&scan, Format::Txt, Options::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedStructure);

    let broken = file(&dir, "rusak.pdf", "%PDF-1.7\nbukan pdf");
    let error = run(&broken, Format::Png, Options::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::CorruptInput);
    let fake = file(&dir, "palsu.pdf", "halo");
    let error = run(&fake, Format::Txt, Options::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::FormatMismatch);

    // Tidak ada file sementara atau folder setengah jadi.
    let left = fs::read_dir(dir.path()).unwrap().any(|e| {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        name.starts_with(".convertergue-") || name == "rusak" || name == "macos-password"
    });
    assert!(!left);
}

#[test]
fn text_and_markdown_become_readable_pdfs() {
    let dir = TempDir::new().unwrap();
    let long = "kata ".repeat(60);
    let lines: String = (1..=100).map(|n| format!("baris {n}\n")).collect();
    let input = file(&dir, "a.txt", format!("{lines}{long}\n{}", "x".repeat(300)));
    let pdf = to(&input, Format::Pdf).output;
    assert!(pages(&pdf, Options::default()).len() > 1);
    let text = fs::read_to_string(to(&pdf, Format::Txt).output).unwrap();
    assert!(text.starts_with("baris 1\nbaris 2\n"));
    assert!(text.contains("baris 100"));
    assert_eq!(text.matches("kata").count(), 60);
    assert_eq!(text.matches('x').count(), 300);
    assert!(
        text.lines().all(|l| l.chars().count() < 120),
        "tidak dibungkus"
    );

    let source = "# Judul\n\nIsi **tebal** Καλημέρα Привет.\n\n- satu\n- dua\n\n![foto](a.png)\n";
    let md = file(&dir, "b.md", source);
    let out = to(&md, Format::Pdf);
    assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
    let text = fs::read_to_string(to(&out.output, Format::Txt).output).unwrap();
    for part in [
        "Judul",
        "Isi tebal Καλημέρα Привет.",
        "• satu\n• dua",
        "[a.png]",
    ] {
        assert!(text.contains(part), "{part} tidak ada di {text:?}");
    }
}

#[test]
fn characters_missing_from_the_font_are_refused() {
    let dir = TempDir::new().unwrap();
    let input = file(&dir, "a.txt", "halo 漢字");
    let error = run(&input, Format::Pdf, Options::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedStructure);
    assert!(error.message.contains('漢'));
    assert!(!dir.path().join("a.pdf").exists());
}

#[test]
fn dpi_only_applies_to_pdf_pages() {
    let dir = TempDir::new().unwrap();
    let pdf = fixture(&dir, "macos-teks.pdf");
    for (target, dpi) in [(Format::Txt, 150), (Format::Png, 10), (Format::Png, 601)] {
        let options = Options {
            dpi: Some(dpi),
            ..Options::default()
        };
        let error = run(&pdf, target, options).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidOptions, "{target:?} {dpi}");
    }
}

#[test]
fn a_cancelled_job_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let pdf = fixture(&dir, "macos-teks.pdf");
    let token = CancelToken::default();
    token.cancel();
    let request = Request {
        input: pdf,
        output_dir: None,
        target: Format::Png,
        options: Options::default(),
        rename_on_conflict: true,
        media: None,
    };
    let error = convert(&request, &token).unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

/// PDF satu halaman dengan isi buatan sendiri, untuk kasus yang tidak bisa dibuat alat biasa.
fn crafted(content: &str, filter: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {}{filter} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).into_bytes());
    }
    let table = out.len();
    out.extend(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    out.extend(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF").into_bytes(),
    );
    out
}

#[test]
fn text_drawn_twice_comes_out_once_and_broken_pages_are_refused() {
    let dir = TempDir::new().unwrap();
    let bold = file(
        &dir,
        "tebal.pdf",
        crafted("BT /F1 12 Tf 2 Tr 20 100 Td (Judul) Tj ET", ""),
    );
    assert_eq!(
        fs::read_to_string(to(&bold, Format::Txt).output).unwrap(),
        "Judul\n"
    );

    let broken = file(
        &dir,
        "rusak.pdf",
        crafted("ini bukan data zlib", " /Filter /FlateDecode"),
    );
    for target in [Format::Txt, Format::Png] {
        let error = run(&broken, target, Options::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::CorruptInput, "{target:?}");
    }
}

#[test]
fn links_and_control_characters_are_not_silently_lost() {
    let dir = TempDir::new().unwrap();
    let md = file(
        &dir,
        "a.md",
        "[bayar](https://example.com/1) ~~lama~~\n\n```\n\tindent\n```\n",
    );
    let pdf = to(&md, Format::Pdf).output;
    let text = fs::read_to_string(to(&pdf, Format::Txt).output).unwrap();
    assert!(text.contains("bayar (https://example.com/1)"), "{text}");
    assert!(text.contains("~~lama~~"), "{text}");

    let txt = file(&dir, "b.txt", "satu\rdua\u{c}tiga\u{7}");
    let made = to(&txt, Format::Pdf);
    let text = fs::read_to_string(to(&made.output, Format::Txt).output).unwrap();
    assert_eq!(text, "satu\ndua\ntiga\n");
    assert_eq!(made.warnings.len(), 1);
}

#[test]
fn a_damaged_image_in_a_folder_stops_the_pdf() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("foto");
    fs::create_dir(&folder).unwrap();
    quadrants().save(folder.join("hal1.png")).unwrap();
    fs::write(folder.join("hal2.jpg"), b"").unwrap();
    assert!(run(&folder, Format::Pdf, Options::default()).is_err());
    assert!(!dir.path().join("foto.pdf").exists());
}
