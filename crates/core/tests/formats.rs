//! YAML, teks, arsip, dan resize.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

use convertergue_core::{
    CancelToken, ConvertError, ErrorCode, Format, Options, Outcome, PackRequest, Request, convert,
    detect, pack,
};
use image::{ImageReader, Rgba, RgbaImage};
use tempfile::TempDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn run(input: &Path, target: Format, options: Options) -> Result<Outcome, ConvertError> {
    let result = convert(
        &Request {
            input: input.to_owned(),
            output_dir: None,
            target,
            options,
            rename_on_conflict: true,
            media: None,
        },
        &CancelToken::default(),
    );
    let left = fs::read_dir(input.parent().unwrap()).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".convertergue-")
    });
    assert!(!left, "file sementara tertinggal");
    result
}

fn text(
    name: &str,
    content: &str,
    target: Format,
    options: Options,
) -> Result<(String, Vec<String>), ErrorCode> {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join(name);
    fs::write(&input, content).unwrap();
    run(&input, target, options)
        .map(|o| (fs::read_to_string(o.output).unwrap(), o.warnings))
        .map_err(|e| e.code)
}

fn plain(name: &str, content: &str, target: Format) -> Result<String, ErrorCode> {
    text(name, content, target, Options::default()).map(|r| r.0)
}

#[test]
fn yaml_keeps_values_and_types() {
    let json = r#"{"a":"no","b":"12","c":1.0,"d":null,"e":[[],{},"x: y"],"f":"baris\n\ndua\n","1":true,"g":"2024-01-01"}"#;
    let yaml = plain("a.json", json, Format::Yaml).unwrap();
    let back = plain("a.yaml", &yaml, Format::Json).unwrap();
    let value = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    assert_eq!(value(&back), value(json));

    let toml = plain("a.yml", "x: 1\ny: {z: [a, b]}\n", Format::Toml).unwrap();
    assert_eq!(
        value(&plain("a.toml", &toml, Format::Json).unwrap()),
        value(r#"{"x":1,"y":{"z":["a","b"]}}"#)
    );
    assert_eq!(
        plain("a.yaml", "- {a: 1, b: x}\n- {a: 2}\n", Format::Csv).unwrap(),
        "a,b\n1,x\n2,\n"
    );
    assert!(
        plain("a.csv", "a,b\n1,x\n", Format::Yaml)
            .unwrap()
            .contains("a: \"1\"")
    );
}

#[test]
fn risky_yaml_is_rejected() {
    use ErrorCode::*;
    let bomb = "a: &a [x,x,x,x,x,x,x,x,x]\nb: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]\nc: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]\nd: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]\ne: &e [*d,*d,*d,*d,*d,*d,*d,*d,*d]\nf: &f [*e,*e,*e,*e,*e,*e,*e,*e,*e]\ng: &g [*f,*f,*f,*f,*f,*f,*f,*f,*f]\nh: [*g,*g,*g,*g,*g,*g,*g,*g,*g]";
    for bad in [
        "a: 1\na: 2",
        "a: 1\n---\nb: 2",
        "a: !Ref x",
        "a: .nan",
        "a: 'x",
        bomb,
        &"[".repeat(5000),
    ] {
        assert_eq!(
            plain("a.yaml", bad, Format::Json),
            Err(CorruptInput),
            "{bad:.40}"
        );
    }
    assert_eq!(
        plain("a.yaml", "- 1", Format::Toml),
        Err(UnsupportedStructure)
    );
    assert_eq!(
        plain("a.yaml", "a: null", Format::Toml),
        Err(UnsupportedStructure)
    );
    let (_, warnings) = text(
        "a.yaml",
        "a: 0.12345678901234567891",
        Format::Json,
        Options::default(),
    )
    .unwrap();
    assert_eq!(warnings.len(), 1);
}

#[test]
fn spreadsheet_formulas_are_reported_or_neutralized() {
    let json = r#"[{"a":"=1+1","b":-5,"c":"-x"}]"#;
    let (csv, warnings) = text("a.json", json, Format::Csv, Options::default()).unwrap();
    assert_eq!((csv.as_str(), warnings.len()), ("a,b,c\n=1+1,-5,-x\n", 1));
    let safe = Options {
        safe_csv: Some(true),
        ..Options::default()
    };
    assert_eq!(
        text("a.json", json, Format::Csv, safe.clone()).unwrap().0,
        "a,b,c\n'=1+1,-5,'-x\n"
    );
    assert_eq!(
        text("a.csv", "a\n1\n", Format::Json, safe),
        Err(ErrorCode::InvalidOptions)
    );
}

#[test]
fn markdown_and_text() {
    let md = "# Judul & isi\n\nHalo **tebal** <script>alert(1)</script> [x](JaVa&#x0A;script:alert(1)) [y](https://a.id)\n\n1. satu\n2. dua\n   - anak\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\nkode <b>\n```\n";
    // Windows melarang "<" dan ">" di nama file.
    let (name, title) = if cfg!(windows) {
        ("a & b.md", "<title>a &amp; b</title>")
    } else {
        ("a <b>.md", "<title>a &lt;b&gt;</title>")
    };
    let (html, warnings) = text(name, md, Format::Html, Options::default()).unwrap();
    assert!(html.contains(title));
    assert!(html.contains("<h1>Judul &amp; isi</h1>") && html.contains("<strong>tebal</strong>"));
    assert!(html.contains("&lt;script&gt;") && !html.contains("<script"));
    assert!(html.contains("<a href=\"\">x</a>") && html.contains("<a href=\"https://a.id\">y</a>"));
    assert_eq!(warnings.len(), 2);

    let txt = plain("a.md", md, Format::Txt).unwrap();
    for part in [
        "Judul & isi\n\nHalo tebal ",
        "y (https://a.id)",
        "1. satu\n2. dua\n  - anak\n",
        "a\tb\n1\t2\n",
        "kode <b>",
    ] {
        assert!(txt.contains(part), "{part:?} tidak ada di {txt:?}");
    }
    let page = plain(
        "a.txt",
        "\u{feff}<img onerror=x>\r\n  spasi & é",
        Format::Html,
    )
    .unwrap();
    assert!(page.contains("&lt;img onerror=x&gt;\r\n  spasi &amp; é</pre>"));
}

#[test]
fn folders_survive_a_round_trip() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("proyek é");
    fs::create_dir_all(source.join("kosong")).unwrap();
    fs::create_dir_all(source.join("a/b")).unwrap();
    fs::write(source.join("a/b/data.txt"), "isi ".repeat(5000)).unwrap();
    fs::write(source.join("nol"), "").unwrap();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    File::options()
        .write(true)
        .open(source.join("nol"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        fs::write(source.join("skrip"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(source.join("skrip"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink("/etc/hosts", source.join("link")).unwrap();
    }
    for target in [Format::Zip, Format::Tar, Format::TarGz] {
        let packed = run(&source, target, Options::default()).unwrap();
        assert_eq!(
            packed.output.file_name().unwrap().to_str().unwrap(),
            format!("proyek é.{}", target.id())
        );
        assert_eq!(detect(&packed.output).unwrap().format, target);
        assert_eq!(packed.warnings.len(), usize::from(cfg!(unix)));

        let out = run(&packed.output, Format::Folder, Options::default())
            .unwrap()
            .output;
        assert_ne!(out, source);
        assert!(
            out.join("kosong").is_dir(),
            "tidak ada folder ganda: {out:?}"
        );
        assert_eq!(
            fs::read(out.join("a/b/data.txt")).unwrap(),
            fs::read(source.join("a/b/data.txt")).unwrap()
        );
        assert_eq!(
            fs::metadata(out.join("nol")).unwrap().modified().unwrap(),
            old
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &str| fs::metadata(out.join(p)).unwrap().permissions().mode();
            assert_eq!(mode("skrip") & 0o100, 0o100);
            assert_eq!(mode("nol") & 0o111, 0);
            assert_eq!(
                mode("") & 0o055,
                0o055,
                "folder hasil bisa dibuka seperti folder biasa"
            );
            assert!(out.join("link").symlink_metadata().is_err());
        }
    }
}

#[test]
fn packing_many_files() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("lain")).unwrap();
    let inputs = vec![dir.path().join("a.txt"), dir.path().join("lain/A.txt")];
    for path in &inputs {
        fs::write(path, "x").unwrap();
    }
    let mut request = PackRequest {
        inputs,
        output_dir: None,
        name: Some("gabungan".into()),
        target: Format::Zip,
        rename_on_conflict: false,
    };
    let done = pack(&request, &CancelToken::default()).unwrap();
    let zip = ZipArchive::new(File::open(&done.output).unwrap()).unwrap();
    let names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    assert_eq!(names, ["a.txt", "A (1).txt"]);
    let code = |r: &PackRequest| pack(r, &CancelToken::default()).unwrap_err().code;
    assert_eq!(code(&request), ErrorCode::OutputExists);

    request.name = Some("../luar".into());
    assert_eq!(code(&request), ErrorCode::InvalidOptions);
    request.name = None;
    request.inputs = vec![dir.path().join("lain")];
    request.output_dir = Some(dir.path().join("lain"));
    assert_eq!(code(&request), ErrorCode::InvalidOptions);
}

fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, content) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap();
}

/// Header ditulis mentah karena crate `tar` menolak membuat path berbahaya.
fn tar_with(path: &Path, name: &str, kind: tar::EntryType, link: &str) {
    let mut header = tar::Header::new_ustar();
    header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
    header.as_old_mut().linkname[..link.len()].copy_from_slice(link.as_bytes());
    header.set_entry_type(kind);
    header.set_mode(0o644);
    header.set_size(0);
    header.set_cksum();
    let mut bytes = header.as_bytes().to_vec();
    bytes.extend([0; 1024]);
    fs::write(path, bytes).unwrap();
}

#[test]
fn hostile_archives_never_leave_the_folder() {
    let dir = TempDir::new().unwrap();
    let home = dir.path().join("kerja");
    fs::create_dir(&home).unwrap();
    let names = [
        "../jahat",
        "a/../../jahat",
        "/jahat",
        "..\\jahat",
        "C:\\jahat",
        "a\\..\\..\\jahat",
    ];
    for name in names {
        let zip = home.join("x.zip");
        zip_with(&zip, &[("aman", b"1"), (name, b"2")]);
        let tar = home.join("x.tar");
        tar_with(&tar, name, tar::EntryType::Regular, "");
        for path in [zip, tar] {
            let error = run(&path, Format::Folder, Options::default()).unwrap_err();
            assert_eq!(error.code, ErrorCode::UnsupportedStructure, "{name}");
        }
    }
    let left: Vec<_> = fs::read_dir(&home)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "hanya arsipnya yang tersisa: {left:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

    for kind in [
        tar::EntryType::Symlink,
        tar::EntryType::Link,
        tar::EntryType::Fifo,
        tar::EntryType::Char,
    ] {
        let tar = home.join("link.tar");
        tar_with(&tar, "tautan", kind, "/etc/hosts");
        let done = run(&tar, Format::Folder, Options::default()).unwrap();
        assert_eq!(done.warnings.len(), 1);
        assert_eq!(fs::read_dir(done.output).unwrap().count(), 0);
    }
}

#[test]
fn broken_and_clashing_archives_fail_cleanly() {
    let dir = TempDir::new().unwrap();
    let zip = dir.path().join("x.zip");
    let code = |p: &Path| run(p, Format::Folder, Options::default()).unwrap_err().code;

    zip_with(&zip, &[("a", b"1"), ("a/b", b"2")]);
    assert_eq!(code(&zip), ErrorCode::UnsupportedStructure);

    zip_with(&zip, &[("a", &b"isi yang cukup panjang ".repeat(50))]);
    let mut bytes = fs::read(&zip).unwrap();
    bytes[45] ^= 0xFF;
    fs::write(&zip, &bytes).unwrap();
    assert_eq!(code(&zip), ErrorCode::CorruptInput);
    fs::write(&zip, &bytes[..60]).unwrap();
    assert_eq!(code(&zip), ErrorCode::CorruptInput);

    let source = dir.path().join("f");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("a"), "x".repeat(9000)).unwrap();
    let packed = run(&source, Format::TarGz, Options::default())
        .unwrap()
        .output;
    let bytes = fs::read(&packed).unwrap();
    fs::write(&packed, &bytes[..bytes.len() - 6]).unwrap();
    assert_eq!(code(&packed), ErrorCode::CorruptInput);

    // Dokumen Office berisi ZIP, tapi bukan arsip yang ingin diekstrak.
    let docx = dir.path().join("surat.docx");
    zip_with(&docx, &[("a", b"1")]);
    assert_eq!(
        detect(&docx).unwrap_err().code,
        ErrorCode::UnsupportedFormat
    );
}

#[test]
fn gzip_single_file() {
    let dir = TempDir::new().unwrap();
    let gz = |name: &str, content: &mut dyn Read| {
        let path = dir.path().join(name);
        let file = File::create(&path).unwrap();
        let mut out = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        std::io::copy(content, &mut out).unwrap();
        out.finish().unwrap();
        path
    };
    let small = gz("data.json.gz", &mut "{}".as_bytes());
    let done = run(&small, Format::Folder, Options::default()).unwrap();
    assert_eq!(done.output, dir.path().join("data.json"));
    assert_eq!(fs::read(&done.output).unwrap(), b"{}");
    let again = run(&small, Format::Folder, Options::default()).unwrap();
    assert_eq!(again.output, dir.path().join("data (1).json"));
}

#[test]
fn resize_keeps_proportions_and_clean_edges() {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join("a.png");
    // Merah solid di kiri, hijau tapi transparan di kanan.
    RgbaImage::from_fn(400, 200, |x, _| {
        if x < 200 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 255, 0, 0])
        }
    })
    .save(&input)
    .unwrap();
    let size = |width, height| Options {
        width,
        height,
        ..Options::default()
    };
    let open = |o: Outcome| {
        ImageReader::open(o.output)
            .unwrap()
            .decode()
            .unwrap()
            .into_rgba8()
    };

    let small = open(run(&input, Format::Png, size(Some(100), Some(100))).unwrap());
    assert_eq!(small.dimensions(), (100, 50));
    for p in small.pixels().filter(|p| p.0[3] > 8) {
        assert!(p.0[0] > 240 && p.0[1] < 12, "warna transparan bocor: {p:?}");
    }
    let done = run(&input, Format::Jpeg, size(None, Some(20))).unwrap();
    assert_eq!(open(done).dimensions(), (40, 20));
    let same = run(&input, Format::Webp, size(Some(4000), None)).unwrap();
    assert_eq!(same.warnings.len(), 1);
    assert_eq!(open(same).dimensions(), (400, 200));
    let error = |t, o| run(&input, t, o).unwrap_err().code;
    assert_eq!(
        error(Format::Png, size(Some(0), None)),
        ErrorCode::InvalidOptions
    );
}

#[test]
fn finder_metadata_and_oversized_tar_names() {
    let dir = TempDir::new().unwrap();
    let zip = dir.path().join("foto.zip");
    zip_with(
        &zip,
        &[("foto/a.txt", b"1"), ("__MACOSX/foto/._a.txt", b"2")],
    );
    let done = run(&zip, Format::Folder, Options::default()).unwrap();
    assert!(done.output.join("a.txt").is_file(), "tidak jadi foto/foto");
    assert_eq!(done.warnings.len(), 1);

    // Entri "nama panjang" 40 MB, yang akan dimuat ke memori oleh crate `tar`.
    let path = dir.path().join("x.tar.gz");
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::GNULongName);
    header.set_size(40 << 20);
    header.set_cksum();
    let content = header
        .as_bytes()
        .chain(std::io::repeat(b'a').take(40 << 20));
    let mut out =
        flate2::write::GzEncoder::new(File::create(&path).unwrap(), flate2::Compression::fast());
    std::io::copy(&mut { content }, &mut out).unwrap();
    out.finish().unwrap();
    let error = run(&path, Format::Folder, Options::default()).unwrap_err();
    assert!(error.message.contains("metadata TAR"), "{error}");
}

#[test]
fn every_data_route_carries_the_values() {
    let mut tested = 0;
    for route in convertergue_core::routes() {
        let sample = match route.input {
            Format::Json => r#"[{"nama":"é, x","n":"7"}]"#,
            Format::Yaml => "- nama: 'é, x'\n  n: '7'\n",
            Format::Csv => "nama,n\n\"é, x\",7\n",
            Format::Toml => "nama = \"é, x\"\nn = \"7\"\n",
            _ => continue,
        };
        // TOML butuh objek di tingkat teratas, bukan array.
        let sample = match (route.input, route.output) {
            (Format::Json, Format::Toml) => r#"{"nama":"é, x","n":"7"}"#,
            (Format::Yaml, Format::Toml) => "nama: 'é, x'\nn: '7'\n",
            _ => sample,
        };
        let name = format!("a.{}", route.input.id());
        let output = plain(&name, sample, route.output)
            .unwrap_or_else(|e| panic!("{:?} -> {:?}: {e:?}", route.input, route.output));
        assert!(output.contains("é, x") && output.contains('7'), "{output}");
        tested += 1;
    }
    println!("{tested} rute data");
    assert!(tested >= 10);
}

#[test]
fn a_background_image_is_a_small_copy_and_the_source_is_untouched() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = convertergue_core::Store::in_memory().unwrap();
    let path = dir.path().join("latar.png");
    image::RgbImage::new(4000, 100).save(&path).unwrap();
    let before = std::fs::read(&path).unwrap();

    store.set_background_image(Some(&path)).unwrap();
    let url = store.background_image().unwrap().unwrap();
    assert!(url.starts_with("data:image/jpeg;base64,"));
    assert_eq!(std::fs::read(&path).unwrap(), before);

    let text = dir.path().join("a.txt");
    std::fs::write(&text, "bukan gambar").unwrap();
    assert!(store.set_background_image(Some(&text)).is_err());
    assert_eq!(store.background_image().unwrap().unwrap(), url);

    store.set_background_image(None).unwrap();
    assert!(store.background_image().unwrap().is_none());
}

#[test]
fn extracting_never_replaces_an_existing_folder() {
    let dir = TempDir::new().unwrap();
    let zip = dir.path().join("x.zip");
    zip_with(&zip, &[("a", b"1"), ("b", b"2")]);
    fs::create_dir(dir.path().join("x")).unwrap();
    fs::create_dir(dir.path().join("x (1)")).unwrap();
    fs::write(dir.path().join("x (1)/milik-orang"), "jangan diganti").unwrap();

    let done = run(&zip, Format::Folder, Options::default()).unwrap();
    assert_eq!(done.output, dir.path().join("x (2)"));
    assert_eq!(fs::read_dir(dir.path().join("x")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(dir.path().join("x (1)")).unwrap().count(), 1);
}
