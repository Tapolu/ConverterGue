// Dibuat otomatis oleh `pnpm bindings`. Jangan diedit.

export type Format = "png" | "jpeg" | "webp" | "bmp" | "heic" | "pdf" | "json" | "csv" | "toml" | "yaml" | "txt" | "md" | "html" | "zip" | "tar" | "tar.gz" | "gz" | "mp3" | "wav" | "flac" | "ogg" | "m4a" | "mp4" | "mov" | "webm" | "mkv" | "folder";

export type ErrorCode = "UNSUPPORTED_FORMAT" | "UNSUPPORTED_STRUCTURE" | "FORMAT_MISMATCH" | "INVALID_OPTIONS" | "PERMISSION_DENIED" | "NOT_FOUND" | "OUTPUT_EXISTS" | "INSUFFICIENT_DISK" | "LIMIT_EXCEEDED" | "CORRUPT_INPUT" | "OUTPUT_INVALID" | "ENGINE_MISSING" | "CANCELLED" | "INTERNAL_ERROR";

export type ConvertError = { code: ErrorCode, message: string, };

export type Detection = { format: Format, 
/**
 * Selalu 0 untuk folder.
 */
bytes: number, 
/**
 * `false` jika isi file dan ekstensinya berbeda (misalnya PNG bernama .jpg).
 */
extensionMatches: boolean, };

export type Engine = "native-image" | "native-data" | "native-text" | "native-archive" | "native-pdf" | "system-image" | "ffmpeg";

export type Operation = "convert" | "extract" | "pack" | "pages";

export type Route = { input: Format, output: Format, operation: Operation, engine: Engine, 
/**
 * `true` jika konversi ini bisa membuang informasi dari file asal.
 */
lossy: boolean, note: string, };

export type JobState = "ready" | "unsupported" | "queued" | "running" | "cancelling" | "completed" | "failed" | "cancelled";

export type Job = { id: number, name: string, detection: Detection | null, routes: Array<Route>, state: JobState, target: Format | null, 
/**
 * Persen selesai, kalau mesinnya bisa melaporkan.
 */
progress: number | null, error: ConvertError | null, outputName: string | null, outputBytes: number | null, warnings: Array<string>, };

export type VideoQuality = "small" | "medium" | "high";

export type Options = { 
/**
 * Kualitas JPEG 1-100 (bawaan 85).
 */
quality?: number, 
/**
 * Lebar maksimum gambar atau video. Proporsi dijaga dan gambar tidak pernah diperbesar.
 */
width?: number, 
/**
 * Tinggi maksimum gambar atau video.
 */
height?: number, 
/**
 * Pemisah kolom CSV, satu karakter ASCII (bawaan koma).
 */
delimiter?: string, 
/**
 * Tambahkan kutip tunggal di depan sel CSV yang bisa dibaca spreadsheet sebagai rumus.
 */
safeCsv?: boolean, 
/**
 * Kualitas video. Kosong: disalin tanpa encode ulang kalau bisa, selain itu `medium`.
 */
videoQuality?: VideoQuality, 
/**
 * Bitrate suara 32-320 kbps. Kosong: disalin kalau bisa, selain itu bawaan per format.
 */
audioKbps?: number, 
/**
 * Kerapatan gambar dari halaman PDF, 36-600 (bawaan 150).
 */
dpi?: number, };

export type Lang = "id" | "en";

export type Theme = "system" | "light" | "dark";

export type Template = "sage" | "teal" | "sky" | "periwinkle" | "lavender" | "orchid" | "rose" | "coral" | "amber" | "slate";

export type Pattern = "plain" | "dots" | "grid" | "lines";

export type Settings = { lang: Lang, theme: Theme, 
/**
 * Lama riwayat disimpan. 0 berarti riwayat dimatikan.
 */
historyDays: number, template: Template, pattern: Pattern, 
/**
 * Panduan awal sudah ditutup.
 */
onboarded: boolean, 
/**
 * Kepekatan panel di atas latar, dalam persen.
 */
surfaceOpacity: number, };

export type Preset = { id: number, name: string, target: Format, options: Options, };

export type HistoryItem = { id: number, 
/**
 * Milidetik sejak 1970 (UTC).
 */
finishedAt: number, name: string, from: Format | null, to: Format, state: JobState, error: ErrorCode | null, outputName: string | null, outputBytes: number | null, };

export type Snapshot = { 
/**
 * Selalu naik; penerima boleh membuang snapshot dengan angka lebih kecil.
 */
revision: number, 
/**
 * `None` berarti hasil disimpan di folder file asal.
 */
outputDir: string | null, jobs: Array<Job>, };
