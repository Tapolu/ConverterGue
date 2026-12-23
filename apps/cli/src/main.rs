use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use convertergue_core::{
    CancelToken, ConvertError, Detection, Format, Options, Outcome, Request, convert, detect,
    routes,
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
        #[arg(long, value_parser = parse_format)]
        to: Format,
        /// Folder hasil yang sudah ada (bawaan: folder file asal)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Kualitas JPEG 1-100 (bawaan 85)
        #[arg(long)]
        quality: Option<u8>,
        /// Pemisah kolom CSV (bawaan koma)
        #[arg(long)]
        delimiter: Option<char>,
        /// Kalau nama hasil sudah dipakai, simpan sebagai "nama (1)" alih-alih gagal
        #[arg(long)]
        rename: bool,
    },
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Formats => {
            if cli.json {
                println!(
                    "{:#}",
                    json!({ "schemaVersion": SCHEMA_VERSION, "routes": routes() })
                );
            } else {
                for r in routes() {
                    println!("{:<5} -> {:<5} {}", r.input.id(), r.output.id(), r.note);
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
            output,
            quality,
            delimiter,
            rename,
        } => {
            let results = files.into_iter().map(|input| {
                let done = convert(
                    &Request {
                        input: input.clone(),
                        output_dir: output.clone(),
                        target: to,
                        options: Options { quality, delimiter },
                        rename_on_conflict: rename,
                    },
                    &CancelToken::default(),
                );
                (input, done)
            });
            report(cli.json, results.collect(), |_, o: &Outcome| {
                println!("{}", o.output.display());
                for w in &o.warnings {
                    eprintln!("catatan: {}: {w}", o.input.display());
                }
            })
        }
    }
}
