//! Aturan Android (ADR 0005): file disalin masuk dan keluar, dan rute yang hasilnya folder dibuang.

use convertergue_core::{Engine, Format, Operation, Route, Snapshot};

/// Di HP tidak ada pemilih folder dan FFmpeg. GZ dikecualikan karena hasilnya satu file.
pub fn works_on_mobile(route: &Route) -> bool {
    route.engine != Engine::Ffmpeg
        && route.operation != Operation::Pages
        && (route.operation != Operation::Extract || route.input == Format::Gz)
}

pub fn for_mobile(mut snapshot: Snapshot) -> Snapshot {
    for job in &mut snapshot.jobs {
        job.routes.retain(works_on_mobile);
    }
    snapshot
}

#[cfg(any(mobile, test))]
pub use files::{export, import, safe_name};

#[cfg(any(mobile, test))]
mod files {
    use std::{
        fs::{self, File},
        io::{self, Read, Write},
        path::{Path, PathBuf},
    };

    /// Nama tampilan diisi app lain, jadi tidak boleh dipakai sebagai path.
    pub fn safe_name(name: &str) -> Option<&str> {
        let bad = matches!(name, "" | "." | "..") || name.len() > 200;
        (!bad && !name.contains(['/', '\\', '\0'])).then_some(name)
    }

    /// Menyalin ke `dir/name`. `dir` harus belum ada; dihapus lagi kalau salinannya gagal.
    pub fn import(mut source: impl Read, dir: &Path, name: &str) -> io::Result<PathBuf> {
        fs::create_dir(dir)?;
        let path = dir.join(name);
        File::create_new(&path)
            .and_then(|mut file| io::copy(&mut source, &mut file))
            .inspect_err(|_| {
                let _ = fs::remove_dir_all(dir);
            })?;
        Ok(path)
    }

    pub fn export(source: &Path, mut destination: impl Write) -> io::Result<()> {
        io::copy(&mut File::open(source)?, &mut destination)?;
        destination.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use convertergue_core::routes;
    use std::{fs, io};

    #[test]
    fn hostile_names_are_refused() {
        for name in [
            "",
            ".",
            "..",
            "a/b",
            "../x",
            "a\\b",
            "a\0b",
            &"x".repeat(201),
        ] {
            assert_eq!(safe_name(name), None, "{name:?}");
        }
        assert_eq!(safe_name("foto liburan.jpg"), Some("foto liburan.jpg"));
    }

    #[test]
    fn copies_in_and_out_and_cleans_up_failures() {
        struct Broken;
        impl io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("putus"))
            }
        }
        let root = std::env::temp_dir().join(format!("cg-transfer-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();

        let copied = import(&b"isi"[..], &root.join("1"), "a.txt").unwrap();
        let mut out = Vec::new();
        export(&copied, &mut out).unwrap();
        assert_eq!(out, b"isi");
        // Nomor yang sama tidak boleh menimpa salinan lama.
        assert!(import(&b"lain"[..], &root.join("1"), "a.txt").is_err());
        assert_eq!(fs::read(&copied).unwrap(), b"isi");
        assert!(import(Broken, &root.join("2"), "b.txt").is_err());
        assert!(!root.join("2").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folder_results_and_media_are_hidden() {
        let shown: Vec<_> = routes().iter().filter(|r| works_on_mobile(r)).collect();
        assert!(
            shown
                .iter()
                .all(|r| r.output != Format::Folder || r.input == Format::Gz)
        );
        assert!(shown.iter().all(|r| r.engine != Engine::Ffmpeg));
        assert!(shown.iter().any(|r| r.input == Format::Png));
        assert!(shown.iter().any(|r| r.operation == Operation::Pack));
    }
}
