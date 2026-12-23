import type { Format, Job } from "./bindings";
import { formatLabel, targetLabel, useT } from "./i18n";
import { formatBytes, isActive } from "./jobs";
import { button, field, link, muted } from "./ui";

interface Props {
  job: Job;
  target: Format | undefined;
  onTarget: (target: Format) => void;
  onCancel: () => void;
  onRemove: () => void;
  onReveal: () => void;
}

export function JobRow({ job, target, onTarget, onCancel, onRemove, onReveal }: Props) {
  const t = useT();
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
            {formatLabel(t, job.detection.format)}
            {job.detection.format !== "folder" && `, ${formatBytes(job.detection.bytes, t.locale)}`}
            {!job.detection.extensionMatches && `, ${t.mismatch}`}
          </p>
        )}
      </div>

      <div className="flex items-center gap-2">
        {job.routes.length > 0 && (
          <select
            className={field}
            aria-label={t.targetFor(job.name)}
            value={target ?? ""}
            disabled={active}
            onChange={(e) => onTarget(e.target.value as Format)}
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
        )}
        {active ? (
          <button
            type="button"
            className={button}
            aria-label={t.cancelJobLabel(job.name)}
            disabled={job.state === "cancelling"}
            onClick={onCancel}
          >
            {t.cancelJob}
          </button>
        ) : (
          <button type="button" className={button} aria-label={t.removeLabel(job.name)} onClick={onRemove}>
            {t.remove}
          </button>
        )}
      </div>

      <div className="col-span-2 flex flex-wrap items-center gap-x-3 text-sm">
        {job.state !== "ready" && (
          <span className={bad ? "font-medium text-red-700 dark:text-red-400" : "font-medium"}>
            {t.state[job.state]}
          </span>
        )}
        {active && job.progress !== null && (
          <>
            <progress
              className="h-2 w-40 accent-green-700"
              aria-label={t.progressLabel(job.name)}
              max={100}
              value={job.progress}
            />
            <span className="tabular-nums">{job.progress}%</span>
          </>
        )}
        {job.error && <span>{job.error.message}</span>}
        {job.state === "completed" && job.outputBytes !== null && (
          <>
            <span className="min-w-0 truncate">
              {job.outputName}, {formatBytes(job.outputBytes, t.locale)}
            </span>
            <button
              type="button"
              className={link}
              aria-label={t.revealLabel(job.outputName ?? "")}
              onClick={onReveal}
            >
              {t.reveal}
            </button>
          </>
        )}
        {job.state === "ready" && note && <span className={muted}>{note}</span>}
        {job.warnings.map((w) => (
          <span key={w} className={muted}>
            {t.note} {w}
          </span>
        ))}
      </div>
    </li>
  );
}
