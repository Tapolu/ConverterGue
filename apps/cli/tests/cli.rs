use std::process::{Command, Output};

use serde_json::Value;

fn cli(dir: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_convertergue"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn batch_reports_each_file_and_exit_codes() {
    let dir = tempfile::TempDir::new().unwrap();
    let names = ["foto liburan é.png", "-aneh.png"];
    for name in names {
        image::RgbImage::new(3, 2)
            .save(dir.path().join(name))
            .unwrap();
    }
    std::fs::write(dir.path().join("rusak.png"), "x").unwrap();

    let args = ["convert", "--to", "jpg", "--json", "--"];
    let out = cli(dir.path(), &[&args[..], &names, &["rusak.png"]].concat());
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["schemaVersion"], 1);
    let ok: Vec<_> = v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ok"].clone())
        .collect();
    assert_eq!(ok, [true, true, false]);
    assert_eq!(v["results"][2]["error"]["code"], "FORMAT_MISMATCH");
    assert!(dir.path().join("foto liburan é.jpg").is_file());
    assert!(dir.path().join("-aneh.jpg").is_file());

    let again = ["convert", names[0], "--to", "jpg"];
    assert_eq!(cli(dir.path(), &again).status.code(), Some(1));
    let renamed = cli(dir.path(), &[&again[..], &["--rename"]].concat());
    assert_eq!(renamed.status.code(), Some(0));
    assert!(dir.path().join("foto liburan é (1).jpg").is_file());

    assert_eq!(
        cli(dir.path(), &["inspect", names[0]]).status.code(),
        Some(0)
    );
    assert_eq!(
        cli(dir.path(), &["convert", "a.png", "--to", "docx"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn archives_presets_and_language() {
    let dir = tempfile::TempDir::new().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_convertergue"))
            .current_dir(dir.path())
            .env("CONVERTERGUE_DATA_DIR", dir.path().join("data"))
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        (out.status.code().unwrap(), text)
    };
    let file = |name: &str| dir.path().join(name);
    std::fs::write(file("a.json"), r#"[{"x":"=1"}]"#).unwrap();
    std::fs::write(file("b.txt"), "hai").unwrap();

    assert_eq!(run(&["pack", "a.json", "b.txt", "--name", "paket"]).0, 0);
    assert_eq!(run(&["extract", "paket.zip"]).0, 0);
    assert_eq!(std::fs::read(file("paket/b.txt")).unwrap(), b"hai");

    let save = [
        "preset",
        "save",
        "Excel",
        "--to",
        "csv",
        "--delimiter",
        ";",
        "--safe-csv",
    ];
    assert_eq!(run(&save).0, 0);
    assert_eq!(run(&["convert", "a.json", "--preset", "Excel"]).0, 0);
    assert_eq!(std::fs::read(file("a.csv")).unwrap(), b"x\n'=1\n");
    let (code, text) = run(&["--lang", "en", "convert", "a.json", "--preset", "tidak"]);
    assert!(code == 1 && text.contains("there is no preset"), "{text}");
    assert_eq!(run(&["convert", "a.json"]).0, 2);
    let (code, text) = run(&["--json", "history", "--clear"]);
    assert!(code == 0 && text.contains("\"history\": []"), "{text}");
}

#[test]
fn media_needs_an_approved_engine() {
    let dir = tempfile::TempDir::new().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_convertergue"))
            .current_dir(dir.path())
            .env("CONVERTERGUE_DATA_DIR", dir.path().join("data"))
            .args(args)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        (out.status.code().unwrap(), v)
    };
    std::fs::write(dir.path().join("a.flac"), "fLaC").unwrap();
    let (code, v) = run(&["--json", "engine", "status"]);
    assert_eq!((code, &v["engine"]), (0, &Value::Null));
    let (code, v) = run(&["--json", "convert", "a.flac", "--to", "mp3"]);
    assert_eq!(code, 1);
    assert_eq!(v["results"][0]["error"]["code"], "ENGINE_MISSING");
    let (code, v) = run(&["--json", "engine", "use", "/bin/ls"]);
    assert_eq!(
        (code, &v["error"]["code"]),
        (1, &Value::from("ENGINE_MISSING"))
    );
}

#[test]
fn images_combine_into_a_pdf_and_pages_come_back_out() {
    let dir = tempfile::TempDir::new().unwrap();
    for name in ["a.png", "b.png"] {
        image::RgbImage::new(30, 20)
            .save(dir.path().join(name))
            .unwrap();
    }
    let out = cli(
        dir.path(),
        &["pack", "a.png", "b.png", "--to", "pdf", "--name", "dua"],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let out = cli(
        dir.path(),
        &["convert", "dua.pdf", "--to", "png", "--dpi", "36", "--json"],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["results"][0]["result"]["to"], "png");
    assert_eq!(
        std::fs::read_dir(dir.path().join("dua")).unwrap().count(),
        2
    );
    let bad = cli(
        dir.path(),
        &["convert", "a.png", "--to", "pdf", "--dpi", "90"],
    );
    assert_eq!(bad.status.code(), Some(1));
}

/// Gambar 100000x100000 di dalam PDF membuat parser meminta puluhan GB.
/// Proses anak yang berhenti, bukan CLI-nya.
#[test]
fn a_hostile_pdf_fails_that_file_only() {
    let dir = tempfile::TempDir::new().unwrap();
    let content = "q 200 0 0 200 0 0 cm /Im1 Do Q";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /XObject << /Im1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /XObject /Subtype /Image /Width 100000 /Height 100000 /ColorSpace /DeviceGray \
         /BitsPerComponent 1 /Length 3 >>\nstream\nabc\nendstream"
            .to_owned(),
    ];
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).into_bytes());
    }
    let table = pdf.len();
    pdf.extend(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    pdf.extend(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF").into_bytes(),
    );
    std::fs::write(dir.path().join("jahat.pdf"), pdf).unwrap();

    let out = cli(
        dir.path(),
        &["--json", "convert", "jahat.pdf", "--to", "png"],
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{v}");
    assert_eq!(v["results"][0]["error"]["code"], "LIMIT_EXCEEDED", "{v}");
    // Tidak ada folder atau file sementara yang tertinggal.
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n != "data")
        .collect();
    assert_eq!(left, ["jahat.pdf"]);
}

#[cfg(target_os = "macos")]
#[test]
fn heic_converts_from_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbImage::from_pixel(64, 48, image::Rgb([10, 120, 200]))
        .save(&png)
        .unwrap();
    let heic = dir.path().join("foto.heic");
    let made = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "heic"])
        .arg(&png)
        .arg("--out")
        .arg(&heic)
        .output()
        .unwrap();
    assert!(made.status.success());
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_convertergue"))
        .args(["convert", "--to", "jpg", "--json"])
        .arg(&heic)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        image::image_dimensions(dir.path().join("foto.jpg")).unwrap(),
        (64, 48)
    );
}
