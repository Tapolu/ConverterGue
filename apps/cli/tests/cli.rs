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
