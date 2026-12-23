// Dibuat otomatis oleh `pnpm bindings`. Jangan diedit.

export type Format = "png" | "jpeg" | "webp" | "bmp" | "json" | "csv" | "toml";

export type ErrorCode = "UNSUPPORTED_FORMAT" | "UNSUPPORTED_STRUCTURE" | "FORMAT_MISMATCH" | "INVALID_OPTIONS" | "PERMISSION_DENIED" | "NOT_FOUND" | "OUTPUT_EXISTS" | "INSUFFICIENT_DISK" | "LIMIT_EXCEEDED" | "CORRUPT_INPUT" | "OUTPUT_INVALID" | "CANCELLED" | "INTERNAL_ERROR";

export type ConvertError = { code: ErrorCode, message: string, };

export type Detection = { format: Format, bytes: number, 
/**
 * `false` jika isi file dan ekstensinya berbeda (misalnya PNG bernama .jpg).
 */
extensionMatches: boolean, };

export type Engine = "native-image" | "native-data";

export type Operation = "convert";

export type Route = { input: Format, output: Format, operation: Operation, engine: Engine, 
/**
 * `true` jika konversi ini bisa membuang informasi dari file asal.
 */
lossy: boolean, note: string, };

export type JobState = "ready" | "unsupported" | "queued" | "running" | "cancelling" | "completed" | "failed" | "cancelled";

export type Job = { id: number, name: string, detection: Detection | null, routes: Array<Route>, state: JobState, target: Format | null, error: ConvertError | null, outputName: string | null, outputBytes: number | null, warnings: Array<string>, };

export type Snapshot = { 
/**
 * Selalu naik; penerima boleh membuang snapshot dengan angka lebih kecil.
 */
revision: number, 
/**
 * `None` berarti hasil disimpan di folder file asal.
 */
outputDir: string | null, jobs: Array<Job>, };
