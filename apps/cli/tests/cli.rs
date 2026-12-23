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
