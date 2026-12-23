import { memo } from "react";
import type { Format, Job } from "./bindings";
import { ErrorHelp } from "./ErrorHelp";
import { formatLabel, targetLabel, useT } from "./i18n";
import { Icon, KindIcon, kindOf } from "./icons";
import { formatBytes, isActive } from "./jobs";
import { field, iconButton, link } from "./ui";

interface Props {
  job: Job;
  target: Format | undefined;
  onTarget: (id: number, target: Format) => void;
  onCancel: (id: number) => void;
  onRemove: (id: number) => void;
  onReveal: (id: number) => void;
}

/** Satu file dibaca dari kiri ke kanan: nama, format asal, panah, format tujuan. */
export const JobRow = memo(function JobRow({ job, target, onTarget, onCancel, onRemove, onReveal }: Props) {
  const t = useT();
  const active = isActive(job);
  const bad = job.state === "failed" || job.state === "unsupported";
  const done = job.state === "completed";
  const shown = target ?? (active ? job.target : null);
  const note = job.routes.find((r) => r.output === shown)?.note;
  const input = job.detection?.format;

  return (
    // Baris di luar layar tidak dihitung tata letaknya. -mx-1 px-1 memberi ruang untuk garis fokus.
    <li className="-mx-3 px-3 py-1 [contain-intrinsic-size:auto_5.25rem] [content-visibility:auto]">
      <div className="card grid grid-cols-[2.25rem_minmax(0,1fr)_auto_2rem] items-center gap-x-3 rounded-lg px-3 py-2.5">
      <span className="grid size-9 place-items-center rounded-lg bg-wash text-accent">
        <KindIcon kind={input && kindOf(input)} />
      </span>
      <p className="truncate font-medium" title={job.name}>
        {job.name}
      </p>

      <div className="flex items-center gap-2.5 text-sm">
        {input && <span className="text-soft">{formatLabel(t, input)}</span>}
        {job.routes.length > 0 && (
          <>
            <span className={shown ? "text-accent" : "text-soft"}>
              <Icon name="arrow" />
            </span>
            <select
              className={`${field} w-32 ${shown ? "font-medium" : ""}`}
              aria-label={t.targetFor(job.name)}
              value={shown ?? ""}
              disabled={active}
              onChange={(e) => onTarget(job.id, e.target.value as Format)}
            >
              <option value="" disabled>
                {t.chooseTarget}
              </option>
              {job.routes.map((r) => (
                <option key={r.output} value={r.output}>
                  {targetLabel(t, r.output)}
                </option>
              ))}
            </select>
          </>
        )}
      </div>

      <button
        type="button"
        className={iconButton}
        aria-label={active ? t.cancelJobLabel(job.name) : t.removeLabel(job.name)}
        title={active ? t.cancelJob : t.remove}
        disabled={job.state === "cancelling"}
        onClick={() => (active ? onCancel : onRemove)(job.id)}
      >
        <Icon name="close" />
      </button>

      <div className="col-span-2 col-start-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-soft">
        {job.state !== "ready" && (
          <span
            className={`flex items-center gap-1 font-medium ${bad ? "text-danger" : done ? "text-accent" : "text-ink"}`}
          >
            {done && <Icon name="check" />}
            {bad && <Icon name="alert" />}
            {t.state[job.state]}
          </span>
        )}
        {active && job.progress !== null && (
          <>
            <progress
              className="h-1.5 min-w-24 flex-1"
              aria-label={t.progressLabel(job.name)}
              max={100}
              value={job.progress}
            />
            <span className="w-9 text-right text-ink tabular-nums">{job.progress}%</span>
          </>
        )}
        {job.error && (
          <>
            <span className="text-ink">{job.error.message}</span>
            <ErrorHelp code={job.error.code} />
          </>
        )}
        {done && job.outputBytes !== null && (
          <>
            <span className="min-w-0 truncate">
              {job.outputName}, {formatBytes(job.outputBytes, t.locale)}
            </span>
            <button
              type="button"
              className={link}
              aria-label={t.revealLabel(job.outputName ?? "")}
              onClick={() => onReveal(job.id)}
            >
              {t.reveal}
            </button>
          </>
        )}
        {job.state === "ready" && job.detection && input !== "folder" && (
          <span>{formatBytes(job.detection.bytes, t.locale)}</span>
        )}
        {job.detection && !job.detection.extensionMatches && <span>{t.mismatch}</span>}
        {job.state === "ready" && note && <span>{note}</span>}
        {job.warnings.map((w) => (
          <span key={w} className="basis-full">
            {t.note} {w}
          </span>
        ))}
      </div>
      </div>
    </li>
  );
});
