import type { Format, Job, JobState } from "./bindings";
import { formatBytes, isActive } from "./jobs";
import { button, field, muted } from "./ui";

const STATE: Record<JobState, string> = {
  ready: "Siap",
  unsupported: "Tidak didukung",
  queued: "Menunggu",
  running: "Memproses…",
  cancelling: "Membatalkan…",
  completed: "Selesai",
  failed: "Gagal",
  cancelled: "Dibatalkan",
};

interface Props {
  job: Job;
  target: Format | undefined;
  onTarget: (target: Format) => void;
  onCancel: () => void;
  onRemove: () => void;
  onReveal: () => void;
}

export function JobRow({ job, target, onTarget, onCancel, onRemove, onReveal }: Props) {
  const active = isActive(job);
  const bad = job.state === "failed" || job.state === "unsupported";
  const note = job.routes.find((r) => r.output === target)?.note;

  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-1 py-3">
      <div className="min-w-0">
        <p className="truncate font-medium" title={job.name}>
          {job.name}
        </p>
        {job.detection && (
          <p className={muted}>
            {job.detection.format.toUpperCase()}, {formatBytes(job.detection.bytes)}
            {!job.detection.extensionMatches && ", ekstensi tidak sesuai isi"}
          </p>
        )}
      </div>

      <div className="flex items-center gap-2">
        {job.routes.length > 0 && (
          <select
            className={field}
            aria-label={`Format tujuan untuk ${job.name}`}
            value={target ?? ""}
            disabled={active}
            onChange={(e) => onTarget(e.target.value as Format)}
          >
            <option value="" disabled>
              Pilih tujuan
            </option>
            {job.routes.map((r) => (
              <option key={r.output} value={r.output}>
                {r.output.toUpperCase()}
              </option>
            ))}
          </select>
        )}
        {active ? (
          <button
            type="button"
            className={button}
            aria-label={`Batalkan ${job.name}`}
            disabled={job.state === "cancelling"}
            onClick={onCancel}
          >
            Batalkan
          </button>
        ) : (
          <button type="button" className={button} aria-label={`Hapus ${job.name} dari daftar`} onClick={onRemove}>
            Hapus
          </button>
        )}
      </div>

      <div className="col-span-2 flex flex-wrap items-center gap-x-3 text-sm">
        {job.state !== "ready" && (
          <span className={bad ? "font-medium text-red-700 dark:text-red-400" : "font-medium"}>
            {STATE[job.state]}
          </span>
        )}
        {job.error && <span>{job.error.message}</span>}
        {job.state === "completed" && job.outputBytes !== null && (
          <>
            <span className="min-w-0 truncate">
              {job.outputName}, {formatBytes(job.outputBytes)}
            </span>
            <button
              type="button"
              className="underline underline-offset-2"
              aria-label={`Buka lokasi ${job.outputName}`}
              onClick={onReveal}
            >
              Buka lokasi
            </button>
          </>
        )}
        {job.state === "ready" && note && <span className={muted}>{note}</span>}
        {job.warnings.map((w) => (
          <span key={w} className={muted}>
            Catatan: {w}
          </span>
        ))}
      </div>
    </li>
  );
}
