use std::{
    io::IsTerminal,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use clap::{Args, Parser, Subcommand};
use convertergue_core::{
    CancelToken, ConvertError, Detection, Engine, Format, Lang, MediaEngine, Options, Outcome,
    PackRequest, Request, Store, VideoQuality, convert, detect, pack, routes, set_lang,
};
use serde::Serialize;
use serde_json::json;

const SCHEMA_VERSION: u32 = 1;

/// Konversi file di komputer sendiri, tanpa upload.
///
/// Exit code: 0 semua berhasil, 1 ada file yang gagal, 2 argumen salah.
#[derive(Parser)]
#[command(name = "convertergue", version)]
struct Cli {
    /// Keluarkan JSON ke stdout
    #[arg(long, global = true)]
    json: bool,
    /// Bahasa pesan: id atau en
    #[arg(long, global = true, value_parser = parse_lang)]
    lang: Option<Lang>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Tampilkan semua konversi yang didukung
    Formats,
    /// Kenali format file dari isinya
    Inspect {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Konversi satu atau banyak file; file yang sudah ada tidak pernah ditimpa
    Convert {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Format tujuan, misalnya jpeg atau csv
        #[arg(long, value_parser = parse_format, required_unless_present = "preset")]
        to: Option<Format>,
        /// Pakai tujuan dan opsi dari preset; opsi lain di perintah ini menggantikannya
        #[arg(long)]
        preset: Option<String>,
        /// Folder hasil yang sudah ada (bawaan: folder file asal)
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[command(flatten)]
        options: OptionArgs,
        /// Kalau nama hasil sudah dipakai, simpan sebagai "nama (1)" alih-alih gagal
        #[arg(long)]
        rename: bool,
    },
    /// Ekstrak ZIP, TAR, TAR.GZ, atau GZ ke folder baru
    Extract {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Folder hasil yang sudah ada (bawaan: folder file asal)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Kalau nama hasil sudah dipakai, simpan sebagai "nama (1)" alih-alih gagal
        #[arg(long)]
        rename: bool,
    },
    /// Gabungkan file dan folder jadi satu arsip, atau gambar jadi satu PDF
    Pack {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// zip, tar, tar.gz, atau pdf
        #[arg(long, value_parser = parse_format, default_value = "zip")]
        to: Format,
        /// Folder hasil yang sudah ada (bawaan: folder sumber pertama)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Nama arsip tanpa ekstensi
        #[arg(long)]
        name: Option<String>,
        /// Kalau nama hasil sudah dipakai, simpan sebagai "nama (1)" alih-alih gagal
        #[arg(long)]
        rename: bool,
    },
    /// Kelola preset, bersama dengan app desktop
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },
    /// Aktifkan FFmpeg untuk audio dan video, bersama dengan app desktop
    Engine {
        #[command(subcommand)]
        action: EngineAction,
    },
    /// Tampilkan riwayat konversi dari app desktop
    History {
        /// Hapus semua riwayat
        #[arg(long)]
        clear: bool,
    },
}

#[derive(Subcommand)]
enum EngineAction {
    /// Tampilkan FFmpeg yang aktif
    Status,
    /// Pakai FFmpeg di lokasi ini, atau yang ditemukan di lokasi umum
    Use { path: Option<PathBuf> },
    /// Berhenti memakai FFmpeg; programnya tidak dihapus
    Remove,
}

#[derive(Subcommand)]
enum PresetAction {
    List,
    /// Simpan preset; nama yang sama diganti
    Save {
        name: String,
        #[arg(long, value_parser = parse_format)]
        to: Format,
        #[command(flatten)]
        options: OptionArgs,
    },
    Delete {
        name: String,
    },
}

#[derive(Args)]
struct OptionArgs {
    /// Kualitas JPEG 1-100 (bawaan 85)
    #[arg(long)]
    quality: Option<u8>,
    /// Lebar maksimum gambar atau video dalam piksel; proporsi tetap, tidak pernah diperbesar
    #[arg(long)]
    width: Option<u32>,
    /// Tinggi maksimum gambar atau video dalam piksel
    #[arg(long)]
    height: Option<u32>,
    /// Pemisah kolom CSV (bawaan koma)
    #[arg(long)]
    delimiter: Option<char>,
    /// Beri awalan ' pada sel CSV yang bisa dibaca spreadsheet sebagai rumus
    #[arg(long)]
    safe_csv: bool,
    /// Kualitas video: small, medium, high (bawaan: disalin kalau bisa, selain itu medium)
    #[arg(long, value_parser = parse_video_quality)]
    video_quality: Option<VideoQuality>,
    /// Bitrate suara 32-320 kbps untuk MP3, OGG, dan M4A
    #[arg(long)]
    audio_kbps: Option<u32>,
    /// Kerapatan gambar dari halaman PDF, 36-600 (bawaan 150)
    #[arg(long)]
    dpi: Option<u32>,
}

impl OptionArgs {
    /// Opsi dari perintah, dilengkapi dengan opsi dari preset.
    fn over(self, base: Options) -> Options {
        Options {
            quality: self.quality.or(base.quality),
            width: self.width.or(base.width),
            height: self.height.or(base.height),
            delimiter: self.delimiter.or(base.delimiter),
            safe_csv: self.safe_csv.then_some(true).or(base.safe_csv),
            video_quality: self.video_quality.or(base.video_quality),
            audio_kbps: self.audio_kbps.or(base.audio_kbps),
            dpi: self.dpi.or(base.dpi),
        }
    }
}

fn parse_video_quality(s: &str) -> Result<VideoQuality, String> {
    match s {
        "small" => Ok(VideoQuality::Small),
        "medium" => Ok(VideoQuality::Medium),
        "high" => Ok(VideoQuality::High),
        _ => Err("pilihan: small, medium, high".to_owned()),
    }
}

fn parse_lang(s: &str) -> Result<Lang, String> {
    match s {
        "id" => Ok(Lang::Id),
        "en" => Ok(Lang::En),
        _ => Err("pilihan: id, en".to_owned()),
    }
}

fn parse_format(s: &str) -> Result<Format, String> {
    Format::from_name(s).ok_or_else(|| {
        let known: Vec<_> = Format::ALL.iter().map(|f| f.id()).collect();
        format!("format tidak dikenal; pilihan: {}", known.join(", "))
    })
}

/// Mencetak hasil per file: yang berhasil ke stdout, masalah ke stderr.
fn report<T: Serialize>(
    as_json: bool,
    results: Vec<(PathBuf, Result<T, ConvertError>)>,
    show: impl Fn(&PathBuf, &T),
) -> ExitCode {
    let failed = results.iter().any(|(_, r)| r.is_err());
    if as_json {
        let items: Vec<_> = results
            .iter()
            .map(|(input, r)| match r {
                Ok(v) => json!({ "ok": true, "input": input.to_string_lossy(), "result": v }),
                Err(e) => json!({ "ok": false, "input": input.to_string_lossy(), "error": e }),
            })
            .collect();
        println!(
            "{:#}",
            json!({ "schemaVersion": SCHEMA_VERSION, "results": items })
        );
    } else {
        for (input, r) in &results {
            match r {
                Ok(v) => show(input, v),
                Err(e) => eprintln!("gagal: {}: {e}", input.display()),
            }
        }
    }
    ExitCode::from(u8::from(failed))
}

fn convert_all(
    as_json: bool,
    files: Vec<PathBuf>,
    output_dir: Option<PathBuf>,
    target: Format,
    options: Options,
    rename_on_conflict: bool,
) -> ExitCode {
    // FFmpeg hanya dibuka kalau memang dibutuhkan.
    let media = if target.is_audio() || target.is_video() {
        Store::open_default().and_then(|store| store.media_engine())
    } else {
        Ok(None)
    };
    let media = match media {
        Ok(engine) => engine.map(Arc::new),
        Err(e) => return print(as_json, "", Err::<(), _>(e), |_| {}),
    };
    let results = files.into_iter().map(|input| {
        let request = Request {
            input: input.clone(),
            output_dir: output_dir.clone(),
            target,
            options: options.clone(),
            rename_on_conflict,
            media: media.clone(),
        };
        (input, with_progress(|token| convert(&request, token)))
    });
    report(as_json, results.collect(), show_outcome)
}

/// Menampilkan persen di stderr, hanya kalau dilihat langsung di terminal.
fn with_progress<T>(run: impl FnOnce(&CancelToken) -> T) -> T {
    if !std::io::stderr().is_terminal() {
        return run(&CancelToken::default());
    }
    let shown = Arc::new(AtomicBool::new(false));
    let seen = shown.clone();
    let result = run(&CancelToken::with_progress(move |percent| {
        seen.store(true, Ordering::Relaxed);
        eprint!("\r{percent}%");
    }));
    if shown.load(Ordering::Relaxed) {
        eprint!("\r    \r");
    }
    result
}

fn engine(as_json: bool, action: EngineAction) -> ExitCode {
    let result = Store::open_default().and_then(|store| {
        match action {
            EngineAction::Status => {}
            EngineAction::Remove => store.set_media_path(None)?,
            EngineAction::Use { path } => {
                let path = match path {
                    // Path relatif tidak berlaku lagi saat dibuka dari folder lain.
                    Some(path) => Some(std::path::absolute(path)?),
                    None => MediaEngine::find(),
                };
                let engine = MediaEngine::open(&path.unwrap_or_default())?;
                store.set_media_path(Some(engine.path()))?;
            }
        }
        store.media_engine()
    });
    let result = result.map(|engine| {
        engine.map(|e| json!({ "path": e.path(), "version": e.version(), "license": e.license() }))
    });
    print(as_json, "engine", result, |engine| match engine {
        Some(e) => println!(
            "FFmpeg {} ({}) {}",
            e["version"].as_str().unwrap_or_default(),
            e["license"].as_str().unwrap_or_default(),
            e["path"].as_str().unwrap_or_default()
        ),
        None => println!("FFmpeg belum aktif. Aktifkan dengan: convertergue engine use"),
    })
}

fn show_outcome(_: &PathBuf, o: &Outcome) {
    println!("{}", o.output.display());
    for w in &o.warnings {
        eprintln!("catatan: {}: {w}", o.input.display());
    }
}

/// Mencetak satu hasil yang tidak terikat ke file tertentu.
fn print<T: Serialize>(
    as_json: bool,
    key: &str,
    result: Result<T, ConvertError>,
    show: impl Fn(&T),
) -> ExitCode {
    let code = ExitCode::from(u8::from(result.is_err()));
    match result {
        Ok(v) if as_json => println!("{:#}", json!({ "schemaVersion": SCHEMA_VERSION, key: v })),
        Err(e) if as_json => {
            println!(
                "{:#}",
                json!({ "schemaVersion": SCHEMA_VERSION, "error": e })
            );
        }
        Ok(v) => show(&v),
        Err(e) => eprintln!("gagal: {e}"),
    }
    code
}

fn preset(as_json: bool, action: PresetAction) -> ExitCode {
    let result = Store::open_default().and_then(|store| {
        match action {
            PresetAction::List => {}
            PresetAction::Save { name, to, options } => {
                store.save_preset(&name, to, &options.over(Options::default()))?;
            }
            PresetAction::Delete { name } => store.delete_preset(store.preset(&name)?.id)?,
        }
        store.presets()
    });
    print(as_json, "presets", result, |presets| {
        for p in presets {
            let options = serde_json::to_string(&p.options).unwrap_or_default();
            println!("{} -> {} {options}", p.name, p.target.id());
        }
    })
}

fn main() -> ExitCode {
    convertergue_core::enable_pdf_worker();
    let cli = Cli::parse();
    set_lang(cli.lang.unwrap_or_default());
    match cli.command {
        Command::Formats => {
            if cli.json {
                println!(
                    "{:#}",
                    json!({ "schemaVersion": SCHEMA_VERSION, "routes": routes() })
                );
            } else {
                for r in routes() {
                    let engine = if r.engine == Engine::Ffmpeg {
                        " [FFmpeg]"
                    } else {
                        ""
                    };
                    let (from, to) = (r.input.id(), r.output.id());
                    println!("{from:<6} -> {to:<6} {}{engine}", r.note);
                }
            }
            ExitCode::SUCCESS
        }
        Command::Inspect { files } => {
            let results = files.into_iter().map(|f| {
                let found = detect(&f);
                (f, found)
            });
            report(cli.json, results.collect(), |input, d: &Detection| {
                let hint = if d.extension_matches {
                    ""
                } else {
                    " (ekstensi tidak sesuai)"
                };
                println!(
                    "{}: {}, {} byte{hint}",
                    input.display(),
                    d.format.id(),
                    d.bytes
                );
            })
        }
        Command::Convert {
            files,
            to,
            preset,
            output,
            options,
            rename,
        } => {
            let base = match preset {
                None => Ok((to, Options::default())),
                Some(name) => Store::open_default()
                    .and_then(|store| store.preset(&name))
                    .map(|p| (to.or(Some(p.target)), p.options)),
            };
            match base {
                Ok((Some(target), base)) => {
                    convert_all(cli.json, files, output, target, options.over(base), rename)
                }
                // Clap sudah mewajibkan --to kalau tidak ada --preset.
                Ok((None, _)) => ExitCode::from(2),
                Err(e) => print(cli.json, "", Err::<(), _>(e), |_| {}),
            }
        }
        Command::Extract {
            files,
            output,
            rename,
        } => convert_all(
            cli.json,
            files,
            output,
            Format::Folder,
            Options::default(),
            rename,
        ),
        Command::Pack {
            inputs,
            to,
            output,
            name,
            rename,
        } => {
            let first = inputs[0].clone();
            let request = PackRequest {
                inputs,
                output_dir: output,
                name,
                target: to,
                rename_on_conflict: rename,
            };
            let done = pack(&request, &CancelToken::default());
            report(cli.json, vec![(first, done)], show_outcome)
        }
        Command::Preset { action } => preset(cli.json, action),
        Command::Engine { action } => engine(cli.json, action),
        Command::History { clear } => {
            let result = Store::open_default().and_then(|store| {
                if clear {
                    store.clear_history()?;
                }
                store.history()
            });
            print(cli.json, "history", result, |items| {
                for h in items {
                    let state = serde_json::to_value(h.state).unwrap_or_default();
                    let state = state.as_str().unwrap_or_default();
                    let output = h.output_name.as_deref().unwrap_or("-");
                    println!("{state:<9} {} -> {output}", h.name);
                }
            })
        }
    }
}
