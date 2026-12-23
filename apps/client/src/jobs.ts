import type { Format, Job, Snapshot } from "./bindings";
import type { StartRequest } from "./ipc";

export interface Settings {
  quality: number;
  delimiter: string;
}

export const isActive = (job: Job) =>
  job.state === "queued" || job.state === "running" || job.state === "cancelling";

/** Tujuan yang dipilih, asalkan memang didukung untuk file ini. */
export const targetOf = (job: Job, chosen: Record<number, Format>) =>
  job.routes.find((r) => r.output === chosen[job.id])?.output;

/** Penanda permintaan, untuk mengenali file yang sudah selesai dengan pengaturan yang sama. */
export const requestKey = (request: StartRequest, outputDir: string | null) => JSON.stringify([request, outputDir]);

/** File yang akan dikonversi. Yang sudah selesai dengan pengaturan sama tidak diulang. */
export function buildRequests(
  { jobs, outputDir }: Pick<Snapshot, "jobs" | "outputDir">,
  chosen: Record<number, Format>,
  s: Settings,
  sent: Record<number, string>,
): StartRequest[] {
  return jobs.flatMap((job) => {
    const target = targetOf(job, chosen);
    if (!target || isActive(job)) return [];
    const csv = target === "csv" || job.detection?.format === "csv";
    const request: StartRequest = {
      id: job.id,
      target,
      ...(target === "jpeg" && { quality: s.quality }),
      ...(csv && { delimiter: s.delimiter }),
    };
    const repeated = job.state === "completed" && sent[job.id] === requestKey(request, outputDir);
    return repeated ? [] : [request];
  });
}

/** Tujuan yang didukung oleh semua file yang bisa dikonversi. */
export function commonTargets(jobs: Job[]): Format[] {
  const [first, ...rest] = jobs.filter((j) => j.routes.length > 0);
  if (!first) return [];
  return first.routes
    .map((r) => r.output)
    .filter((f) => rest.every((j) => j.routes.some((r) => r.output === f)));
}

export function formatBytes(bytes: number): string {
  const units = ["byte", "KB", "MB", "GB"];
  let i = 0;
  let n = bytes;
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000;
    i++;
  }
  return `${n.toLocaleString("id-ID", { maximumFractionDigits: i === 0 ? 0 : 1 })} ${units[i]}`;
}
