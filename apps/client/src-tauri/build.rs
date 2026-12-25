use std::{env, fs, io, path::Path};

fn main() -> io::Result<()> {
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android") {
        android_release_manifest()?;
    }
    tauri_build::build();
    Ok(())
}

/// `gen/android` dibuat `tauri android init` dan tidak masuk git, jadi tambahan untuk build release disalin di sini.
fn android_release_manifest() -> io::Result<()> {
    let source = Path::new("android/AndroidManifest.release.xml");
    println!("cargo:rerun-if-changed={}", source.display());
    let app = Path::new("gen/android/app/src");
    if app.is_dir() {
        let release = app.join("release");
        println!(
            "cargo:rerun-if-changed={}",
            release.join("AndroidManifest.xml").display()
        );
        fs::create_dir_all(&release)?;
        fs::copy(source, release.join("AndroidManifest.xml"))?;
    }
    Ok(())
}
