//! Audio dan video lewat FFmpeg milik pengguna. FFmpeg tidak dibundel; lihat ADR 0004.

use std::{
    collections::HashSet,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::mpsc::{RecvTimeoutError, channel},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::{CancelToken, ConvertError, Engine, ErrorCode, Format, Options, Route, lang::tr};

const PROBE_TIMEOUT: Duration = Duration::from_secs(30);
/// FFmpeg melapor tiap setengah detik; diam selama ini berarti macet.
const STALL_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_PROBE_OUTPUT: usize = 4 << 20;
const MAX_ERROR_OUTPUT: usize = 8 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum VideoQuality {
    Small,
    Medium,
    High,
}

/// FFmpeg yang sudah disetujui pengguna dan berhasil diperiksa.
#[derive(Debug, Clone)]
pub struct MediaEngine {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    version: String,
    license: &'static str,
    encoders: HashSet<String>,
}

fn program(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn engine_error(message: String) -> ConvertError {
    ConvertError::new(ErrorCode::EngineMissing, message)
}

impl MediaEngine {
    /// Mencari FFmpeg di lokasi umum tanpa menjalankannya. PATH sengaja tidak dipakai.
    pub fn find() -> Option<PathBuf> {
        let dirs: &[&str] = if cfg!(windows) {
            &[
                "C:\\ffmpeg\\bin",
                "C:\\Program Files\\ffmpeg\\bin",
                "C:\\ProgramData\\chocolatey\\bin",
            ]
        } else {
            &[
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/opt/local/bin",
                "/usr/bin",
            ]
        };
        // winget menaruh program portabel di folder pengguna.
        let winget = std::env::var_os("LOCALAPPDATA")
            .filter(|_| cfg!(windows))
            .map(|d| Path::new(&d).join("Microsoft\\WinGet\\Links"));
        dirs.iter()
            .map(PathBuf::from)
            .chain(winget)
            .map(|d| d.join(program("ffmpeg")))
            .find(|p| p.is_file() && p.with_file_name(program("ffprobe")).is_file())
    }

    /// Menjalankan FFmpeg di `path` untuk membaca versi dan encoder-nya.
    /// Panggil hanya untuk path yang dipilih pengguna.
    pub fn open(path: &Path) -> Result<Self, ConvertError> {
        let named = path
            .file_stem()
            .is_some_and(|n| n.eq_ignore_ascii_case("ffmpeg"));
        let ffprobe = path.with_file_name(program("ffprobe"));
        if !named || !path.is_absolute() || !path.is_file() || !ffprobe.is_file() {
            return Err(engine_error(tr!(
                "pilih file ffmpeg yang satu folder dengan ffprobe",
                "choose the ffmpeg file that sits next to ffprobe"
            )));
        }
        let ask = |argument: &str| {
            let mut command = command(path);
            command.args(["-hide_banner", argument]);
            capture(command, &CancelToken::default())
                .map_err(|e| engine_error(e.message))
                .and_then(|(status, text, _)| {
                    if status.success() {
                        Ok(text)
                    } else {
                        Err(engine_error(tr!(
                            "FFmpeg tidak bisa dijalankan",
                            "FFmpeg could not be started"
                        )))
                    }
                })
        };
        let about = ask("-version")?;
        let version = about
            .strip_prefix("ffmpeg version ")
            .and_then(|rest| rest.split_whitespace().next())
            .ok_or_else(|| engine_error(tr!("file itu bukan FFmpeg", "that file is not FFmpeg")))?
            .to_owned();
        let license = if about.contains("--enable-nonfree") {
            "nonfree"
        } else if about.contains("--enable-gpl") {
            "GPL"
        } else {
            "LGPL"
        };
        // Baris encoder: " V....D libx264    keterangan".
        let encoders = ask("-encoders")?
            .lines()
            .skip_while(|l| !l.contains("------"))
            .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
            .collect();
        Ok(Self {
            ffmpeg: path.to_owned(),
            ffprobe,
            version,
            license,
            encoders,
        })
    }

    pub fn path(&self) -> &Path {
        &self.ffmpeg
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// "LGPL", "GPL", atau "nonfree", dari konfigurasi build-nya.
    pub fn license(&self) -> &'static str {
        self.license
    }

    fn encoder(&self, candidates: &[&'static str]) -> Option<&'static str> {
        candidates
            .iter()
            .copied()
            .find(|c| self.encoders.contains(*c))
    }

    fn supports(&self, target: Format) -> bool {
        spec(target).is_some_and(|s| {
            self.encoder(s.audio).is_some()
                && (s.video.is_empty() || self.encoder(s.video).is_some())
        })
    }
}

/// Memastikan rute media punya FFmpeg dengan encoder yang dibutuhkan.
pub(crate) fn require<'a>(
    engine: Option<&'a MediaEngine>,
    route: &Route,
) -> Result<Option<&'a MediaEngine>, ConvertError> {
    if route.engine != Engine::Ffmpeg {
        return Ok(None);
    }
    match engine {
        None => Err(engine_error(tr!(
            "audio dan video butuh FFmpeg; aktifkan di Pengaturan atau `convertergue engine use`",
            "audio and video need FFmpeg; enable it in Settings or with `convertergue engine use`"
        ))),
        Some(e) if e.supports(route.output) => Ok(Some(e)),
        Some(_) => Err(engine_error(tr!(
            "FFmpeg ini tidak punya encoder untuk {}",
            "this FFmpeg has no encoder for {}",
            route.output.id()
        ))),
    }
}

struct Spec {
    muxer: &'static str,
    /// Encoder menurut urutan pilihan; yang pertama tersedia dipakai.
    video: &'static [&'static str],
    audio: &'static [&'static str],
    /// Codec sumber yang bisa disalin tanpa encode ulang.
    copy: &'static [&'static str],
    default_kbps: Option<u32>,
}

fn spec(target: Format) -> Option<Spec> {
    let audio = |muxer, audio, copy, default_kbps| Spec {
        muxer,
        video: &[],
        audio,
        copy,
        default_kbps,
    };
    Some(match target {
        Format::Mp3 => audio("mp3", &["libmp3lame"], &["mp3"], Some(192)),
        Format::Wav => audio("wav", &["pcm_s16le"], &[], None),
        Format::Flac => audio("flac", &["flac"], &["flac"], None),
        Format::Ogg => audio(
            "ogg",
            &["libvorbis", "libopus"],
            &["vorbis", "opus"],
            Some(160),
        ),
        Format::M4a => audio("ipod", &["aac"], &["aac"], Some(192)),
        Format::Mp4 => Spec {
            muxer: "mp4",
            video: &["libx264", "h264_videotoolbox"],
            audio: &["aac"],
            copy: &["h264", "aac"],
            default_kbps: Some(160),
        },
        Format::Webm => Spec {
            muxer: "webm",
            video: &["libvpx-vp9"],
            audio: &["libopus"],
            copy: &["vp8", "vp9", "av1", "opus", "vorbis"],
            default_kbps: Some(128),
        },
        _ => return None,
    })
}

/// Demuxer ditetapkan dari hasil deteksi. Kalau FFmpeg menebak sendiri, playlist yang
/// menyamar jadi video bisa menyuruhnya membaca file atau alamat lain.
fn demuxer(format: Format) -> Option<&'static str> {
    Some(match format {
        Format::Mp3 => "mp3",
        Format::Wav => "wav",
        Format::Flac => "flac",
        Format::Ogg => "ogg",
        Format::M4a | Format::Mp4 | Format::Mov => "mov",
        Format::Webm | Format::Mkv => "matroska",
        _ => return None,
    })
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
    }
    command
}

/// `file:` mencegah nama seperti "concat:a|b" dibaca sebagai protokol.
fn file_url(path: &Path) -> std::ffi::OsString {
    let mut url = std::ffi::OsString::from("file:");
    url.push(path);
    url
}

/// Menjalankan proses sampai selesai. Saat dibatalkan atau macet, prosesnya dimatikan.
/// Mengembalikan status dan bagian akhir stderr.
fn run(
    mut command: Command,
    cancel: &CancelToken,
    silence: Duration,
    on_line: &mut dyn FnMut(&str),
) -> Result<(ExitStatus, String), ConvertError> {
    let mut child = command.spawn()?;
    let (send, lines) = channel();
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let errors = child.stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let (mut tail, mut buffer) = (Vec::new(), [0; 4096]);
            while let Ok(n @ 1..) = stderr.read(&mut buffer) {
                tail.extend_from_slice(&buffer[..n]);
                let extra = tail.len().saturating_sub(MAX_ERROR_OUTPUT);
                tail.drain(..extra);
            }
            String::from_utf8_lossy(&tail).into_owned()
        })
    });

    let mut last = Instant::now();
    let mut open = true;
    let outcome = loop {
        if let Err(e) = cancel.check() {
            break Err(e);
        }
        if last.elapsed() > silence {
            break Err(ConvertError::new(
                ErrorCode::LimitExceeded,
                tr!("FFmpeg berhenti merespons", "FFmpeg stopped responding"),
            ));
        }
        let wait = Duration::from_millis(50);
        if open {
            match lines.recv_timeout(wait) {
                Ok(line) => {
                    last = Instant::now();
                    on_line(&line);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => open = false,
            }
        } else {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => break Err(e.into()),
            }
        }
    };
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let errors = errors.and_then(|t| t.join().ok()).unwrap_or_default();
    Ok((outcome?, errors))
}

fn capture(
    command: Command,
    cancel: &CancelToken,
) -> Result<(ExitStatus, String, String), ConvertError> {
    let mut text = String::new();
    let (status, errors) = run(command, cancel, PROBE_TIMEOUT, &mut |line| {
        if text.len() < MAX_PROBE_OUTPUT {
            text.push_str(line);
            text.push('\n');
        }
    })?;
    Ok((status, text, errors))
}

#[derive(Deserialize)]
struct Probe {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Container,
}

#[derive(Deserialize, Default)]
struct Container {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    pix_fmt: Option<String>,
    color_transfer: Option<String>,
    channels: Option<u32>,
    bits_per_raw_sample: Option<String>,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Deserialize, Default)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

impl Stream {
    fn codec(&self) -> &str {
        self.codec_name.as_deref().unwrap_or_default()
    }

    fn above_16_bit(&self) -> bool {
        let bits = self.bits_per_raw_sample.as_deref().map(str::parse::<u32>);
        self.codec().starts_with("pcm_f") || matches!(bits, Some(Ok(17..)))
    }
}

impl Probe {
    fn kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Stream> {
        self.streams.iter().filter(move |s| {
            s.codec_type.as_deref() == Some(kind) && s.disposition.attached_pic == 0
        })
    }

    fn seconds(&self) -> Option<f64> {
        let seconds: f64 = self.format.duration.as_ref()?.parse().ok()?;
        (seconds > 0.0).then_some(seconds)
    }
}

fn probe(
    engine: &MediaEngine,
    path: &Path,
    demuxer: &str,
    cancel: &CancelToken,
) -> Result<Probe, ConvertError> {
    let mut command = command(&engine.ffprobe);
    command
        .args(["-v", "error", "-protocol_whitelist", "file", "-f", demuxer])
        .args(["-of", "json", "-show_entries"])
        .arg(
            "format=duration:stream=codec_type,codec_name,pix_fmt,color_transfer,channels,\
             bits_per_raw_sample:stream_disposition=attached_pic",
        )
        .arg("-i")
        .arg(file_url(path));
    let (status, text, errors) = capture(command, cancel)?;
    if !status.success() {
        return Err(failure(&errors));
    }
    serde_json::from_str(&text)
        .map_err(|e| ConvertError::new(ErrorCode::InternalError, e.to_string()))
}

/// Pesan FFmpeg memuat path dan alamat memori, jadi hanya inti barisnya yang ditampilkan.
fn failure(errors: &str) -> ConvertError {
    if errors.contains("No space left on device") {
        return ConvertError::new(
            ErrorCode::InsufficientDisk,
            tr!("disk penuh", "the disk is full"),
        );
    }
    let line = errors
        .lines()
        .map(|l| l.rsplit("] ").next().unwrap_or(l).trim())
        .find(|l| !l.is_empty())
        .unwrap_or("?");
    let line: String = line.chars().filter(|c| !c.is_control()).take(160).collect();
    ConvertError::new(
        ErrorCode::CorruptInput,
        tr!(
            "FFmpeg tidak bisa memproses file ini: {line}",
            "FFmpeg could not process this file: {line}"
        ),
    )
}

/// Mengonversi `input` ke file sementara `output` yang sudah dibuat, lalu memeriksa hasilnya.
#[expect(clippy::too_many_arguments)]
pub(crate) fn convert(
    engine: &MediaEngine,
    input: &Path,
    from: Format,
    to: Format,
    options: &Options,
    output: &Path,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<(), ConvertError> {
    let unsupported = || {
        ConvertError::new(
            ErrorCode::InternalError,
            tr!("rute media tidak dikenal", "unknown media route"),
        )
    };
    let spec = spec(to).ok_or_else(unsupported)?;
    let demuxer = demuxer(from).ok_or_else(unsupported)?;
    let source = probe(engine, input, demuxer, cancel)?;
    let video = source.kind("video").next();
    let audio = source.kind("audio").next();
    let needs_video = !spec.video.is_empty();
    let missing = |m| Err(ConvertError::new(ErrorCode::UnsupportedStructure, m));
    if needs_video && video.is_none() {
        return missing(tr!(
            "file ini tidak punya gambar video",
            "this file has no video"
        ));
    }
    if !needs_video && audio.is_none() {
        return missing(tr!("file ini tidak punya suara", "this file has no audio"));
    }

    let mut command = command(&engine.ffmpeg);
    command
        .args(["-hide_banner", "-nostdin", "-nostats", "-loglevel", "error"])
        .args(["-progress", "pipe:1", "-max_alloc", "1073741824"])
        .args(["-protocol_whitelist", "file", "-f", demuxer, "-i"])
        .arg(file_url(input));

    if let (true, Some(video)) = (needs_video, video) {
        command.args(["-map", "0:V:0"]);
        // Format wadah saja yang berubah: tidak perlu encode ulang, kualitas tetap.
        let copy = from != to
            && options.video_quality.is_none()
            && options.width.is_none()
            && options.height.is_none()
            && spec.copy.contains(&video.codec())
            && (to != Format::Mp4 || video.pix_fmt.as_deref() == Some("yuv420p"));
        if copy {
            command.args(["-c:v", "copy"]);
        } else {
            encode_video(&mut command, engine.encoder(spec.video), options);
            let hdr = ["smpte2084", "arib-std-b67"];
            if video
                .color_transfer
                .as_deref()
                .is_some_and(|c| hdr.contains(&c))
            {
                warnings.push(tr!(
                    "video HDR jadi SDR, warnanya bisa terlihat pudar",
                    "HDR video became SDR, colors may look washed out"
                ));
            }
        }
    }
    if let Some(audio) = audio {
        command.args(["-map", "0:a:0"]);
        let copy = from != to && options.audio_kbps.is_none() && spec.copy.contains(&audio.codec());
        if copy {
            command.args(["-c:a", "copy"]);
        } else {
            encode_audio(&mut command, engine, &spec, to, options, audio, warnings);
        }
    }

    let tracks = source.kind("audio").count();
    if tracks > 1 {
        warnings.push(tr!(
            "hanya trek suara pertama dari {tracks} yang dipakai",
            "only the first of {tracks} audio tracks was used"
        ));
    }
    if source.kind("subtitle").next().is_some() {
        warnings.push(tr!("subtitle tidak ikut", "subtitles were not included"));
    }
    if source
        .streams
        .iter()
        .any(|s| s.disposition.attached_pic == 1)
    {
        warnings.push(tr!(
            "gambar sampul tidak ikut",
            "cover art was not included"
        ));
    }

    // Video sering memuat lokasi GPS. Judul dan artis lagu tetap dibawa.
    let metadata = match from {
        f if f.is_video() => "-1",
        // Ogg menyimpan tag di stream, bukan di wadahnya.
        Format::Ogg => "0:s:0",
        _ => "0",
    };
    command.args(["-map_metadata", metadata, "-map_chapters", "-1"]);
    if matches!(to, Format::Mp4 | Format::M4a) {
        command.args(["-movflags", "+faststart"]);
    }
    if to == Format::Wav {
        command.args(["-rf64", "auto"]);
    }
    command.args(["-f", spec.muxer, "-y"]).arg(file_url(output));

    let total = source.seconds();
    let (status, errors) = run(command, cancel, STALL_TIMEOUT, &mut |line| {
        let done = line
            .strip_prefix("out_time_us=")
            .and_then(|t| t.parse::<f64>().ok());
        if let (Some(done), Some(total)) = (done, total) {
            cancel.report(done / 1e6 / total);
        }
    })?;
    if !status.success() {
        return Err(failure(&errors));
    }
    verify(
        engine,
        output,
        to,
        needs_video,
        audio.is_some(),
        total,
        cancel,
        warnings,
    )?;
    if !errors.trim().is_empty() {
        warnings.push(tr!(
            "sebagian data sumber rusak, periksa hasilnya",
            "part of the source is damaged, check the result"
        ));
    }
    Ok(())
}

fn encode_video(command: &mut Command, encoder: Option<&str>, options: &Options) {
    let quality = options.video_quality.unwrap_or(VideoQuality::Medium);
    let pick = |small, medium, high| match quality {
        VideoQuality::Small => small,
        VideoQuality::Medium => medium,
        VideoQuality::High => high,
    };
    let encoder = encoder.unwrap_or_default();
    command.args(["-c:v", encoder]);
    match encoder {
        "libx264" => command.args(["-preset", "medium", "-crf", pick("28", "23", "19")]),
        "h264_videotoolbox" => command.args(["-q:v", pick("45", "60", "75")]),
        _ => command
            .args(["-crf", pick("38", "32", "26"), "-b:v", "0"])
            .args(["-row-mt", "1", "-deadline", "good", "-cpu-used", "4"]),
    };
    // Muat di dalam batas, tidak pernah diperbesar. H.264 butuh sisi genap.
    let limit = |side: &str, max: Option<u32>| match max {
        Some(max) => format!("min({side}\\,{max})"),
        None => side.to_owned(),
    };
    let scale = format!(
        "scale=w={}:h={}:force_original_aspect_ratio=decrease:force_divisible_by=2",
        limit("iw", options.width),
        limit("ih", options.height),
    );
    command.args(["-vf", &scale, "-pix_fmt", "yuv420p"]);
}

fn encode_audio(
    command: &mut Command,
    engine: &MediaEngine,
    spec: &Spec,
    to: Format,
    options: &Options,
    source: &Stream,
    warnings: &mut Vec<String>,
) {
    let mut encoder = engine.encoder(spec.audio).unwrap_or_default();
    match to {
        Format::Wav if source.above_16_bit() => encoder = "pcm_s24le",
        // Tanpa ini, sumber lossy disimpan 24-bit dan ukurannya membengkak percuma.
        Format::Flac if !source.above_16_bit() => {
            command.args(["-sample_fmt", "s16"]);
        }
        _ => {}
    }
    command.args(["-c:a", encoder]);
    if let Some(default) = spec.default_kbps {
        let kbps = options.audio_kbps.unwrap_or(default);
        command.args(["-b:a", &format!("{kbps}k")]);
        if source.channels.is_some_and(|c| c > 2) && encoder != "aac" {
            command.args(["-ac", "2"]);
            warnings.push(tr!(
                "suara surround digabung jadi stereo",
                "surround sound was mixed down to stereo"
            ));
        }
    }
}

#[expect(clippy::too_many_arguments)]
fn verify(
    engine: &MediaEngine,
    output: &Path,
    format: Format,
    video: bool,
    audio: bool,
    expected: Option<f64>,
    cancel: &CancelToken,
    warnings: &mut Vec<String>,
) -> Result<(), ConvertError> {
    let invalid = || {
        ConvertError::new(
            ErrorCode::OutputInvalid,
            tr!(
                "hasil FFmpeg tidak bisa dibaca kembali",
                "the FFmpeg output could not be read back"
            ),
        )
    };
    let result = probe(engine, output, demuxer(format).unwrap_or_default(), cancel)
        .map_err(|_| invalid())?;
    let complete = (!video || result.kind("video").next().is_some())
        && (!audio || result.kind("audio").next().is_some());
    let seconds = result.seconds().filter(|_| complete).ok_or_else(invalid)?;
    // Durasi MP3 tanpa header hanya perkiraan, jadi selisih tidak otomatis berarti gagal.
    if let Some(expected) = expected
        && (seconds - expected).abs() > 1.0 + expected * 0.02
    {
        warnings.push(tr!(
            "durasi hasil {seconds:.0} detik, sedangkan sumbernya {expected:.0} detik",
            "the result is {seconds:.0} seconds long, the source says {expected:.0} seconds"
        ));
    }
    Ok(())
}
