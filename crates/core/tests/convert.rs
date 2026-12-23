use std::{fs, path::Path};

use convertergue_core::{
    CancelToken, ErrorCode, Format, Options, Request, convert, detect, routes,
};
use image::{DynamicImage, ImageEncoder, Rgba, RgbaImage};
use serde_json::{Value, json};
use tempfile::TempDir;

fn run(
    dir: &TempDir,
    name: &str,
    target: Format,
    options: Options,
) -> Result<convertergue_core::Outcome, convertergue_core::ConvertError> {
    let out = dir.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let result = convert(
        &Request {
            input: dir.path().join(name),
            output_dir: Some(out.clone()),
            target,
            options,
            rename_on_conflict: false,
        },
        &CancelToken::default(),
    );
    // Sukses atau gagal, file sementara tidak boleh tertinggal.
    for entry in fs::read_dir(out).unwrap() {
        let name = entry.unwrap().file_name();
        assert!(!name.to_string_lossy().starts_with(".convertergue-"));
    }
    result
}

fn data(name: &str, content: &str, target: Format) -> Result<String, ErrorCode> {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(name), content).unwrap();
    run(&dir, name, target, Options::default())
        .map(|o| fs::read_to_string(o.output).unwrap())
        .map_err(|e| e.code)
}

/// Gambar 4x2: kiri merah solid, kanan sepenuhnya transparan.
fn sample() -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::from_fn(4, 2, |x, _| {
        if x < 2 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    }))
}

fn write_sample(path: &Path, format: Format) {
    match format {
        Format::Jpeg | Format::Bmp => DynamicImage::ImageRgb8(sample().into_rgb8()).save(path),
        _ => sample().save(path),
    }
    .unwrap();
}

#[test]
fn every_image_route_produces_a_readable_file() {
    let mut tested = 0;
    for route in routes().iter().filter(|r| r.input.is_image()) {
        let dir = TempDir::new().unwrap();
        let name = format!("a.{}", route.input.extensions()[0]);
        let source = dir.path().join(&name);
        write_sample(&source, route.input);
        let before = fs::read(&source).unwrap();

        let done = run(&dir, &name, route.output, Options::default()).unwrap();
        assert_eq!(detect(&done.output).unwrap().format, route.output);
        let img = image::open(&done.output).unwrap();
        assert_eq!((img.width(), img.height()), (4, 2));
        assert_eq!(fs::read(&source).unwrap(), before);
        tested += 1;
    }
    assert_eq!(tested, 12);
}

#[test]
fn alpha_is_kept_or_flattened_to_white() {
    for (target, expected) in [
        (Format::Webp, [0, 0, 0, 0]),
        (Format::Bmp, [255, 255, 255, 255]),
    ] {
        let dir = TempDir::new().unwrap();
        write_sample(&dir.path().join("a.png"), Format::Png);
        let done = run(&dir, "a.png", target, Options::default()).unwrap();
        let img = image::open(done.output).unwrap().into_rgba8();
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(3, 0).0, expected);
        assert_eq!(done.warnings.is_empty(), target == Format::Webp);
    }
}

#[test]
fn jpeg_quality_changes_the_result() {
    let dir = TempDir::new().unwrap();
    let noise = image::RgbImage::from_fn(64, 64, |x, y| {
        image::Rgb([(x * 37 + y * 91) as u8, (x * y) as u8, (x ^ y) as u8])
    });
    let mut sizes = vec![];
    for q in [20, 95] {
        let name = format!("q{q}.png");
        noise.save(dir.path().join(&name)).unwrap();
        let options = Options {
            quality: Some(q),
            ..Options::default()
        };
        sizes.push(
            run(&dir, &name, Format::Jpeg, options)
                .unwrap()
                .output_bytes,
        );
    }
    assert!(sizes[0] < sizes[1]);
}

#[test]
fn matching_color_profile_is_kept_and_wrong_one_is_dropped() {
    for (space, kept) in [(b"RGB ", true), (b"CMYK", false)] {
        let dir = TempDir::new().unwrap();
        let mut icc = vec![0u8; 128];
        icc[16..20].copy_from_slice(space);
        let mut encoder = image::codecs::png::PngEncoder::new(
            fs::File::create(dir.path().join("a.png")).unwrap(),
        );
        encoder.set_icc_profile(icc.clone()).unwrap();
        DynamicImage::ImageRgb8(sample().into_rgb8())
            .write_with_encoder(encoder)
            .unwrap();
        let done = run(&dir, "a.png", Format::Jpeg, Options::default()).unwrap();
        let bytes = fs::read(done.output).unwrap();
        assert_eq!(bytes.windows(128).any(|w| w == icc), kept);
        assert_eq!(done.warnings.is_empty(), kept);
    }
}

#[test]
fn exif_rotation_is_applied_to_pixels() {
    let dir = TempDir::new().unwrap();
    // TIFF little-endian minimal dengan satu tag: Orientation = 6 (putar 90 derajat).
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut encoder =
        image::codecs::png::PngEncoder::new(fs::File::create(dir.path().join("a.png")).unwrap());
    encoder.set_exif_metadata(exif).unwrap();
    sample().write_with_encoder(encoder).unwrap();
    let done = run(&dir, "a.png", Format::Webp, Options::default()).unwrap();
    let img = image::open(done.output).unwrap();
    assert_eq!((img.width(), img.height()), (2, 4));
}

#[test]
fn never_overwrites_and_never_touches_source() {
    let dir = TempDir::new().unwrap();
    write_sample(&dir.path().join("a.png"), Format::Png);
    fs::create_dir(dir.path().join("out")).unwrap();
    let existing = dir.path().join("out/a.jpg");
    fs::write(&existing, "punya user").unwrap();
    let err = run(&dir, "a.png", Format::Jpeg, Options::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::OutputExists);
    assert_eq!(fs::read(&existing).unwrap(), b"punya user");
}

#[test]
fn wrong_extension_is_reported_and_fake_or_broken_images_fail() {
    let dir = TempDir::new().unwrap();
    write_sample(&dir.path().join("real.png"), Format::Png);
    fs::rename(dir.path().join("real.png"), dir.path().join("a.jpg")).unwrap();
    let found = detect(&dir.path().join("a.jpg")).unwrap();
    assert_eq!(
        (found.format, found.extension_matches),
        (Format::Png, false)
    );

    fs::write(dir.path().join("fake.png"), "halo").unwrap();
    let err = run(&dir, "fake.png", Format::Jpeg, Options::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::FormatMismatch);

    let mut cut = fs::read(dir.path().join("a.jpg")).unwrap();
    cut.truncate(45);
    fs::write(dir.path().join("cut.png"), cut).unwrap();
    let err = run(&dir, "cut.png", Format::Jpeg, Options::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::CorruptInput);

    fs::write(dir.path().join("empty.png"), "").unwrap();
    let err = run(&dir, "empty.png", Format::Jpeg, Options::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::CorruptInput);
}

#[test]
fn oversized_dimensions_are_rejected() {
    let dir = TempDir::new().unwrap();
    // Header BMP yang mengaku 60000x60000 piksel tanpa data.
    let mut bmp = b"BM".to_vec();
    bmp.extend([0; 8]);
    bmp.extend(54u32.to_le_bytes());
    bmp.extend(40u32.to_le_bytes());
    bmp.extend(60_000i32.to_le_bytes());
    bmp.extend(60_000i32.to_le_bytes());
    bmp.extend([1, 0, 24, 0]);
    bmp.extend([0; 24]);
    fs::write(dir.path().join("big.bmp"), bmp).unwrap();
    let err = run(&dir, "big.bmp", Format::Png, Options::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::LimitExceeded);
}

#[test]
fn json_and_csv() {
    let csv = data(
        "a.json",
        r#"[{"nama":"Kopi, \"susu\"","harga":12.5},{"harga":null,"stok":true}]"#,
        Format::Csv,
    )
    .unwrap();
    assert_eq!(
        csv,
        "nama,harga,stok\n\"Kopi, \"\"susu\"\"\",12.5,\n,,true\n"
    );

    let text = data(
        "a.csv",
        "\u{feff}kode,kota\r\n007,Yogya é\r\n",
        Format::Json,
    )
    .unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value, json!([{"kode": "007", "kota": "Yogya é"}]));
}

#[test]
fn json_and_toml_round_trip() {
    let source = json!({"b": {"x": [1, 2]}, "a": "teks", "n": -1.5, "list": [{"k": true}]});
    let toml = data("a.json", &source.to_string(), Format::Toml).unwrap();
    let back = data("a.toml", &toml, Format::Json).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&back).unwrap(), source);
}

#[test]
fn data_that_would_be_lost_is_rejected() {
    use ErrorCode::{CorruptInput, UnsupportedStructure};
    for (name, content, target, code) in [
        (
            "a.json",
            r#"[{"a":{"b":1}}]"#,
            Format::Csv,
            UnsupportedStructure,
        ),
        ("a.json", r#"{"a":1}"#, Format::Csv, UnsupportedStructure),
        ("a.json", "[]", Format::Csv, UnsupportedStructure),
        (
            "a.json",
            r#"{"a":null}"#,
            Format::Toml,
            UnsupportedStructure,
        ),
        ("a.json", "[1]", Format::Toml, UnsupportedStructure),
        (
            "a.json",
            r#"[{"id":123456789012345678901234}]"#,
            Format::Csv,
            UnsupportedStructure,
        ),
        (
            "a.json",
            r#"{"id":18446744073709551615}"#,
            Format::Toml,
            UnsupportedStructure,
        ),
        ("a.csv", "a,a\n1,2\n", Format::Json, UnsupportedStructure),
        ("a.csv", "a,b\n1\n", Format::Json, CorruptInput),
        ("a.toml", "a = inf", Format::Json, UnsupportedStructure),
        ("a.toml", "a = ", Format::Json, CorruptInput),
        ("a.json", "{", Format::Toml, CorruptInput),
    ] {
        assert_eq!(data(name, content, target).unwrap_err(), code, "{content}");
    }
    // Angka panjang di dalam teks tetap boleh, begitu juga desimal biasa.
    let ok = r#"[{"id":"123456789012345678901234","t":"\"9","n":0.1,"e":1e3}]"#;
    assert!(data("a.json", ok, Format::Csv).is_ok());
}

#[test]
fn invalid_options_and_routes() {
    let dir = TempDir::new().unwrap();
    write_sample(&dir.path().join("a.png"), Format::Png);
    fs::write(dir.path().join("a.json"), r#"[{"a":"1","b":"2"}]"#).unwrap();
    let quality = |q| Options {
        quality: Some(q),
        ..Options::default()
    };
    let delimiter = |d| Options {
        delimiter: Some(d),
        ..Options::default()
    };
    for (name, target, options, code) in [
        ("a.png", Format::Jpeg, quality(0), ErrorCode::InvalidOptions),
        (
            "a.png",
            Format::Webp,
            quality(80),
            ErrorCode::InvalidOptions,
        ),
        (
            "a.png",
            Format::Jpeg,
            delimiter(';'),
            ErrorCode::InvalidOptions,
        ),
        (
            "a.json",
            Format::Csv,
            delimiter('"'),
            ErrorCode::InvalidOptions,
        ),
        (
            "a.png",
            Format::Csv,
            Options::default(),
            ErrorCode::UnsupportedFormat,
        ),
        (
            "a.png",
            Format::Png,
            Options::default(),
            ErrorCode::UnsupportedFormat,
        ),
    ] {
        assert_eq!(run(&dir, name, target, options).unwrap_err().code, code);
    }
    let done = run(&dir, "a.json", Format::Csv, delimiter(';')).unwrap();
    assert_eq!(fs::read_to_string(done.output).unwrap(), "a;b\n1;2\n");
}

#[cfg(unix)]
#[test]
fn output_uses_normal_file_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    write_sample(&dir.path().join("a.png"), Format::Png);
    let normal = fs::metadata(dir.path().join("a.png"))
        .unwrap()
        .permissions();
    let done = run(&dir, "a.png", Format::Jpeg, Options::default()).unwrap();
    let output = fs::metadata(done.output).unwrap().permissions();
    assert_eq!(output.mode(), normal.mode());
}
