//! Audio dan video dengan FFmpeg yang terpasang di mesin ini.
//! Tanpa FFmpeg tes ini gagal; setel CONVERTERGUE_SKIP_MEDIA=1 untuk melewatinya dengan sengaja.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use convertergue_core::{
    CancelToken, ConvertError, Engine, ErrorCode, Format, JobState, MediaEngine, Options, Outcome,
    Queue, Request, Store, VideoQuality, convert, detect, routes,
};
use tempfile::TempDir;

static ENGINE: LazyLock<Option<Arc<MediaEngine>>> = LazyLock::new(|| {
    if std::env::var_os("CONVERTERGUE_SKIP_MEDIA").is_some() {
        eprintln!("tes media dilewati");
        return None;
    }
    let path = std::env::var_os("CONVERTERGUE_FFMPEG")
        .map(PathBuf::from)
        .or_else(MediaEngine::find)
        .expect("FFmpeg tidak ada");
    Some(Arc::new(MediaEngine::open(&path).unwrap()))
});

/// Membuat file contoh. `args` ditulis dengan spasi sebagai pemisah.
fn make(engine: &MediaEngine, path: &Path, args: &str) {
    let done = Command::new(engine.path())
        .args(["-v", "error", "-nostdin", "-y"])
        .args(args.split_whitespace())
        .arg(path)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

const PICTURE: &str = "-f lavfi -i testsrc=s=320x240:d=2:r=10";
const SOUND: &str = "-f lavfi -i sine=d=2";

fn sample(engine: &MediaEngine, dir: &Path, format: Format) -> PathBuf {
    let path = dir.join(format!("contoh.{}", format.extensions()[0]));
    let codecs = match format {
        Format::Mp4 | Format::Mkv => "-c:v libx264 -pix_fmt yuv420p -c:a aac",
        // Codec yang tidak bisa disalin ke mp4 maupun webm.
        Format::Mov => "-c:v mpeg4 -c:a pcm_s16le",
        Format::Webm => "-c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus",
        Format::Ogg => "-c:a libopus",
        _ => "",
    };
    let picture = if format.is_video() { PICTURE } else { "" };
    make(
        engine,
        &path,
        &format!("{picture} {SOUND} {codecs} -metadata title=Judul"),
    );
    path
}

fn probe(engine: &MediaEngine, path: &Path, entries: &str) -> String {
    let out = Command::new(engine.path().with_file_name("ffprobe"))
        .args(["-v", "error", "-of", "csv=p=0", "-show_entries", entries])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .replace('\n', " ")
}

fn run(
    engine: &Arc<MediaEngine>,
    input: &Path,
    target: Format,
    options: Options,
    cancel: &CancelToken,
) -> Result<Outcome, ConvertError> {
    let result = convert(
        &Request {
            input: input.to_owned(),
            output_dir: None,
            target,
            options,
            rename_on_conflict: true,
            media: Some(engine.clone()),
        },
        cancel,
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

fn simple(
    engine: &Arc<MediaEngine>,
    input: &Path,
    target: Format,
) -> Result<Outcome, ConvertError> {
    run(
        engine,
        input,
        target,
        Options::default(),
        &CancelToken::default(),
    )
}

fn every_route(video: bool) {
    let Some(engine) = &*ENGINE else { return };
    let dir = TempDir::new().unwrap();
    let mut tested = 0;
    for route in routes() {
        if route.engine != Engine::Ffmpeg || route.input.is_video() != video {
            continue;
        }
        let input = dir
            .path()
            .join(format!("contoh.{}", route.input.extensions()[0]));
        if !input.exists() {
            sample(engine, dir.path(), route.input);
            assert_eq!(detect(&input).unwrap().format, route.input);
        }
        let before = fs::read(&input).unwrap();
        let name = format!("{:?} -> {:?}", route.input, route.output);
        let done = simple(engine, &input, route.output).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(fs::read(&input).unwrap(), before);
        assert_eq!(done.warnings, [""; 0], "{name}");
        assert_eq!(detect(&done.output).unwrap().format, route.output, "{name}");

        let seconds: f64 = probe(engine, &done.output, "format=duration")
            .parse()
            .unwrap();
        assert!((1.9..2.2).contains(&seconds), "{name}: {seconds} detik");
        let kinds = probe(engine, &done.output, "stream=codec_type");
        let expected = if route.output.is_video() {
            "video audio"
        } else {
            "audio"
        };
        assert_eq!(kinds, expected, "{name}");
        let tags = probe(engine, &done.output, "format_tags=title:stream_tags=title");
        // WAV menyimpan judul juga; video tidak membawa metadata apa pun.
        assert_eq!(tags.contains("Judul"), !video, "{name}: {tags:?}");
        fs::remove_file(done.output).unwrap();
        tested += 1;
    }
    assert_eq!(tested, 20);
}

#[test]
fn every_audio_route() {
    every_route(false);
}

#[test]
fn every_video_route() {
    every_route(true);
}

#[test]
fn matching_codecs_are_copied_unless_options_ask_otherwise() {
    let Some(engine) = &*ENGINE else { return };
    let dir = TempDir::new().unwrap();
    let mkv = sample(engine, dir.path(), Format::Mkv);
    let hash = |path: &Path| {
        let out = Command::new(engine.path())
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-map", "0:v", "-c", "copy", "-f", "framemd5", "-"])
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let sizes: Vec<_> = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split(',').nth(4).unwrap().trim().to_owned())
            .collect();
        sizes
    };
    let copied = simple(engine, &mkv, Format::Mp4).unwrap();
    assert_eq!(hash(&copied.output), hash(&mkv));

    let quality = |q| Options {
        video_quality: Some(q),
        ..Options::default()
    };
    let token = CancelToken::default();
    let small = run(
        engine,
        &mkv,
        Format::Mp4,
        quality(VideoQuality::Small),
        &token,
    )
    .unwrap();
    let high = run(
        engine,
        &mkv,
        Format::Mp4,
        quality(VideoQuality::High),
        &token,
    )
    .unwrap();
    assert!(small.output_bytes < high.output_bytes);

    // Dibatasi, proporsi tetap, sisi genap, dan tidak pernah diperbesar.
    let size = |width, height| Options {
        width,
        height,
        ..Options::default()
    };
    for (options, expected) in [
        (size(Some(101), None), "100,76"),
        (size(Some(5000), Some(120)), "160,120"),
        (size(Some(5000), None), "320,240"),
    ] {
        let done = run(engine, &mkv, Format::Mp4, options, &token).unwrap();
        assert_eq!(probe(engine, &done.output, "stream=width,height"), expected);
    }

    let wav = sample(engine, dir.path(), Format::Wav);
    let kbps = |k| Options {
        audio_kbps: Some(k),
        ..Options::default()
    };
    let low = run(engine, &wav, Format::Mp3, kbps(64), &token).unwrap();
    let full = run(engine, &wav, Format::Mp3, kbps(320), &token).unwrap();
    assert!(low.output_bytes * 3 < full.output_bytes);
    for (target, options) in [
        (Format::Mp3, kbps(8)),
        (Format::Flac, kbps(128)),
        (Format::Mp3, quality(VideoQuality::High)),
    ] {
        let error = run(engine, &wav, target, options, &token).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidOptions);
    }
}

#[test]
fn sound_depth_and_channels() {
    let Some(engine) = &*ENGINE else { return };
    let dir = TempDir::new().unwrap();
    let deep = dir.path().join("dalam.wav");
    make(engine, &deep, &format!("{SOUND} -c:a pcm_s24le"));
    let flac = simple(engine, &deep, Format::Flac).unwrap().output;
    assert_eq!(probe(engine, &flac, "stream=bits_per_raw_sample"), "24");
    let wav = simple(engine, &flac, Format::Wav).unwrap().output;
    assert_eq!(probe(engine, &wav, "stream=codec_name"), "pcm_s24le");

    let surround = dir.path().join("s.wav");
    make(engine, &surround, &format!("{SOUND} -ac 6"));
    let done = simple(engine, &surround, Format::Ogg).unwrap();
    assert_eq!(done.warnings.len(), 1);
    assert_eq!(probe(engine, &done.output, "stream=channels"), "2");
}

#[test]
fn unusual_and_hostile_inputs() {
    let Some(engine) = &*ENGINE else { return };
    let dir = TempDir::new().unwrap();
    let path = |name: &str| dir.path().join(name);
    let code = |p: &Path, t| simple(engine, p, t).unwrap_err().code;

    let silent = path("bisu.mp4");
    make(engine, &silent, &format!("{PICTURE} -c:v libx264"));
    assert_eq!(code(&silent, Format::Mp3), ErrorCode::UnsupportedStructure);
    assert!(simple(engine, &silent, Format::Webm).is_ok());
    let blind = path("suara.mp4");
    make(engine, &blind, SOUND);
    assert_eq!(code(&blind, Format::Webm), ErrorCode::UnsupportedStructure);

    // Playlist tidak boleh membuat FFmpeg membaca file lain.
    let good = sample(engine, dir.path(), Format::Mp3);
    let list = format!("#EXTM3U\n#EXTINF:2,\nfile://{}\n", good.display());
    fs::write(path("daftar.mp4"), &list).unwrap();
    assert_eq!(
        detect(&path("daftar.mp4")).unwrap_err().code,
        ErrorCode::FormatMismatch
    );
    let disguised = [&b"\0\0\0\x18ftypisom"[..], list.as_bytes()].concat();
    fs::write(path("samar.mp4"), disguised).unwrap();
    assert_eq!(
        code(&path("samar.mp4"), Format::Mp3),
        ErrorCode::CorruptInput
    );

    // Nama yang mirip opsi atau protokol.
    let odd = path("-y concat:a|b é.mp3");
    fs::copy(&good, &odd).unwrap();
    assert!(
        simple(engine, &odd, Format::Wav)
            .unwrap()
            .output
            .ends_with("-y concat:a|b é.wav")
    );

    // Video terpotong: bagian yang ada diselamatkan, tapi harus diberi tahu.
    let full = path("penuh.mp4");
    make(
        engine,
        &full,
        &format!("{PICTURE} {SOUND} -c:v libx264 -movflags +faststart"),
    );
    let bytes = fs::read(&full).unwrap();
    fs::write(path("potong.mp4"), &bytes[..bytes.len() * 6 / 10]).unwrap();
    match simple(engine, &path("potong.mp4"), Format::Webm) {
        Ok(done) => assert!(!done.warnings.is_empty()),
        Err(e) => assert_eq!(e.code, ErrorCode::CorruptInput),
    }
}

#[test]
fn heic_is_not_video_and_wrong_programs_are_refused() {
    let dir = TempDir::new().unwrap();
    let heic = dir.path().join("a.heic");
    fs::write(&heic, b"\0\0\0\x18ftypheic\0\0\0\0mif1heic").unwrap();
    assert_eq!(detect(&heic).unwrap().format, Format::Heic);
    // AVIF memakai wadah yang sama dan belum didukung.
    fs::write(&heic, b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif").unwrap();
    assert_eq!(detect(&heic).unwrap_err().code, ErrorCode::FormatMismatch);

    // Program pengganti di bawah hanya ada di Unix.
    if cfg!(windows) {
        return;
    }
    let fake = dir.path().join("ffmpeg");
    fs::copy("/bin/echo", &fake).unwrap();
    let refused = |p: &Path| MediaEngine::open(p).unwrap_err().code == ErrorCode::EngineMissing;
    assert!(refused(&fake), "tanpa ffprobe");
    fs::copy("/bin/echo", dir.path().join("ffprobe")).unwrap();
    assert!(refused(&fake), "bukan FFmpeg");
    assert!(refused(Path::new("/bin/ls")));
}

#[test]
fn queue_follows_the_engine_reports_progress_and_cancels() {
    let Some(engine) = &*ENGINE else { return };
    let dir = TempDir::new().unwrap();
    let long = dir.path().join("lama.mkv");
    make(
        engine,
        &long,
        "-f lavfi -i testsrc=s=1280x720:d=60:r=30 -c:v libx264 -preset ultrafast",
    );

    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let queue = Queue::new(Arc::new(Store::in_memory().unwrap()), move |q| {
        log.lock()
            .unwrap()
            .extend(q.snapshot().jobs.first().and_then(|j| j.progress));
    });
    queue.add([long]);
    let job = || queue.snapshot().jobs[0].clone();
    assert_eq!(job().state, JobState::Unsupported);
    assert_eq!(job().error.unwrap().code, ErrorCode::EngineMissing);
    queue.set_media(Some(engine.clone()));
    assert_eq!((job().state, job().routes.len()), (JobState::Ready, 5));

    queue
        .start([(1, Format::Webm, Options::default())])
        .unwrap();
    let begin = Instant::now();
    while job().progress.is_none() {
        assert!(
            begin.elapsed() < Duration::from_secs(30),
            "tidak ada progres"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let stop = Instant::now();
    queue.cancel(&[1]);
    assert!(queue.wait(Duration::from_secs(5)));
    assert!(stop.elapsed() < Duration::from_secs(1));
    assert_eq!(job().state, JobState::Cancelled);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert!(seen.lock().unwrap().iter().all(|p| (1..=99).contains(p)));

    queue.set_media(None);
    assert!(job().routes.is_empty());
}
