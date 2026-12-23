import type { Format, Job, Options, Snapshot, VideoQuality } from "./bindings";
import type { StartRequest } from "./ipc";

/** Opsi yang sedang diatur di layar. Yang tidak relevan untuk suatu file tidak ikut dikirim. */
export interface Draft {
  quality: number;
  delimiter: string;
  width?: number | undefined;
  height?: number | undefined;
  safeCsv: boolean;
  /** Kosong berarti otomatis: disalin tanpa encode ulang kalau bisa. */
  videoQuality?: VideoQuality | undefined;
  audioKbps?: number | undefined;
}

export const DEFAULTS: Draft = { quality: 85, delimiter: ",", safeCsv: false };

export type Chosen = Record<number, Format>;

const IMAGES: Format[] = ["png", "jpeg", "webp", "bmp"];
export const isImage = (format: Format | undefined) => format !== undefined && IMAGES.includes(format);

const VIDEOS: Format[] = ["mp4", "webm"];
export const isVideo = (format: Format | undefined) => format !== undefined && VIDEOS.includes(format);

/** Suara lossy yang bitrate-nya bisa diatur. */
const BITRATE: Format[] = ["mp3", "ogg", "m4a"];
export const hasBitrate = (format: Format | undefined) => format !== undefined && BITRATE.includes(format);

export const isActive = (job: Job) =>
  job.state === "queued" || job.state === "running" || job.state === "cancelling";

/** Pekerjaan gabungan tidak punya file sumber sendiri, jadi tidak bisa digabung lagi. */
export const isPackJob = (job: Job) => job.detection === null && job.target !== null;

/** Tujuan yang dipilih, asalkan memang didukung untuk file ini. */
export const targetOf = (job: Job, chosen: Chosen) => job.routes.find((r) => r.output === chosen[job.id])?.output;

export function optionsFor(target: Format, input: Format | undefined, draft: Draft): Options {
  const sized = isImage(target) || isVideo(target);
  return {
    ...(target === "jpeg" && { quality: draft.quality }),
    ...(sized && draft.width !== undefined && { width: draft.width }),
    ...(sized && draft.height !== undefined && { height: draft.height }),
    ...(isVideo(target) && draft.videoQuality && { videoQuality: draft.videoQuality }),
    ...(hasBitrate(target) && draft.audioKbps !== undefined && { audioKbps: draft.audioKbps }),
    ...((target === "csv" || input === "csv") && { delimiter: draft.delimiter }),
    ...(target === "csv" && draft.safeCsv && { safeCsv: true }),
  };
}

/** Penanda permintaan, untuk mengenali file yang sudah selesai dengan pengaturan yang sama. */
export const requestKey = (request: StartRequest, outputDir: string | null) => JSON.stringify([request, outputDir]);

/** File yang akan dikonversi. Yang sudah selesai dengan pengaturan sama tidak diulang. */
export function buildRequests(
  { jobs, outputDir }: Pick<Snapshot, "jobs" | "outputDir">,
  chosen: Chosen,
  draft: Draft,
  sent: Record<number, string>,
): StartRequest[] {
  return jobs.flatMap((job) => {
    const target = targetOf(job, chosen);
    if (!target || isActive(job)) return [];
    const request = { id: job.id, target, options: optionsFor(target, job.detection?.format, draft) };
    const repeated = job.state === "completed" && sent[job.id] === requestKey(request, outputDir);
    return repeated ? [] : [request];
  });
}

/** Memilih satu tujuan untuk semua file yang mendukungnya. */
export function chooseAll(jobs: Job[], target: Format, now: Chosen): Chosen {
  const matching = jobs.filter((j) => !isActive(j) && j.routes.some((r) => r.output === target));
  return { ...now, ...Object.fromEntries(matching.map((j) => [j.id, target])) };
}

/** Tujuan yang didukung oleh semua file yang bisa dikonversi. */
export function commonTargets(jobs: Job[]): Format[] {
  const [first, ...rest] = jobs.filter((j) => j.routes.length > 0);
  if (!first) return [];
  return first.routes
    .map((r) => r.output)
    .filter((f) => rest.every((j) => j.routes.some((r) => r.output === f)));
}

export function formatBytes(bytes: number, locale: string): string {
  const units = ["byte", "KB", "MB", "GB"];
  let i = 0;
  let n = bytes;
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000;
    i++;
  }
  return `${n.toLocaleString(locale, { maximumFractionDigits: i === 0 ? 0 : 1 })} ${units[i]}`;
}
