import { useState } from "react";
import type { Format, Job, Preset, Route } from "./bindings";
import { formatLabel, targetLabel, useT } from "./i18n";
import { cancelJobs, packJobs, pickFiles, removeJobs, revealOutput, startJobs } from "./ipc";
import { JobRow } from "./JobRow";
import {
  type Chosen,
  DEFAULTS,
  type Draft,
  buildRequests,
  chooseAll,
  commonTargets,
  isActive,
  isPackJob,
  requestKey,
  targetOf,
} from "./jobs";
import { OptionsBar } from "./OptionsBar";
import { OutputFolder } from "./OutputFolder";
import { button, field, muted, primary } from "./ui";
import type { Run } from "./useQueue";

interface Props {
  jobs: Job[];
  outputDir: string | null;
  routes: Route[];
  presets: Preset[];
  dragging: boolean;
  run: Run;
  reload: () => Promise<void>;
}

export function ConvertView({ jobs, outputDir, routes, presets, dragging, run, reload }: Props) {
  const t = useT();
  const [chosen, setChosen] = useState<Chosen>({});
  const [draft, setDraft] = useState<Draft>(DEFAULTS);
  const [sent, setSent] = useState<Record<number, string>>({});
  const [archive, setArchive] = useState<Format>("zip");

  const requests = buildRequests({ jobs, outputDir }, chosen, draft, sent);
  const active = jobs.filter(isActive);
  const done = jobs.filter((j) => j.state === "completed").length;
  const failed = jobs.filter((j) => j.state === "failed").length;
  const targets = commonTargets(jobs);
  const usable = presets.filter((p) => jobs.some((j) => j.routes.some((r) => r.output === p.target)));
  const packable = jobs.filter((j) => !isPackJob(j));
  const builtIn = routes.filter((r) => r.engine !== "ffmpeg" && r.input !== "folder");
  const inputs = [...new Set(builtIn.map((r) => r.input))];
  const archives = routes.filter((r) => r.operation === "pack").map((r) => r.output);

  const start = () => {
    setSent((now) => ({ ...now, ...Object.fromEntries(requests.map((r) => [r.id, requestKey(r, outputDir)])) }));
    run(startJobs(requests));
  };

  const applyPreset = (preset: Preset | undefined) => {
    if (!preset) return;
    setDraft({ ...DEFAULTS, ...preset.options });
    setChosen((now) => chooseAll(jobs, preset.target, now));
  };

  return (
    <>
      <main
        className={`min-h-0 flex-1 overflow-y-auto px-6 py-4 ${dragging ? "bg-green-50 outline-2 -outline-offset-8 outline-dashed outline-green-700 dark:bg-green-950 dark:outline-green-400" : ""}`}
      >
        {jobs.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
            <p className="text-lg font-medium">{dragging ? t.dropHere : t.dropHint}</p>
            <div className="flex items-center gap-3">
              <button type="button" className={primary} onClick={() => run(pickFiles())}>
                {t.pickFiles}
              </button>
              <button type="button" className={button} onClick={() => run(pickFiles(true))}>
                {t.pickFolder}
              </button>
            </div>
            {inputs.length > 0 && (
              <p className={`max-w-lg ${muted}`}>
                {inputs.map((f) => formatLabel(t, f)).join(", ")}. {t.mediaHint} {t.local}
              </p>
            )}
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <button type="button" className={button} onClick={() => run(pickFiles())}>
                {t.addFiles}
              </button>
              <button type="button" className={button} onClick={() => run(pickFiles(true))}>
                {t.addFolder}
              </button>
              {jobs.length > 1 && targets.length > 0 && (
                <select
                  className={field}
                  aria-label={t.setAllLabel}
                  value=""
                  onChange={(e) => setChosen((now) => chooseAll(jobs, e.target.value as Format, now))}
                >
                  <option value="" disabled>
                    {t.setAll}
                  </option>
                  {targets.map((f) => (
                    <option key={f} value={f}>
                      {targetLabel(t, f)}
                    </option>
                  ))}
                </select>
              )}
              {usable.length > 0 && (
                <select
                  className={field}
                  aria-label={t.usePresetLabel}
                  value=""
                  onChange={(e) => applyPreset(presets.find((p) => String(p.id) === e.target.value))}
                >
                  <option value="" disabled>
                    {t.usePreset}
                  </option>
                  {usable.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              )}
              <button
                type="button"
                className={`${button} ml-auto`}
                disabled={active.length === jobs.length}
                onClick={() => run(removeJobs(jobs.map((j) => j.id)))}
              >
                {t.clearList}
              </button>
            </div>
            <ul className="mt-2 divide-y divide-neutral-200 dark:divide-neutral-800">
              {jobs.map((job) => (
                <JobRow
                  key={job.id}
                  job={job}
                  target={targetOf(job, chosen)}
                  onTarget={(target) => setChosen((now) => ({ ...now, [job.id]: target }))}
                  onCancel={() => run(cancelJobs([job.id]))}
                  onRemove={() => run(removeJobs([job.id]))}
                  onReveal={() => run(revealOutput(job.id))}
                />
              ))}
            </ul>
            {packable.length > 1 && (
              <div className="flex items-center gap-2 border-t border-neutral-200 pt-3 dark:border-neutral-800">
                <button
                  type="button"
                  className={button}
                  onClick={() => run(packJobs(packable.map((j) => j.id), archive))}
                >
                  {t.merge}
                </button>
                <select
                  className={field}
                  aria-label={t.mergeAs}
                  value={archive}
                  onChange={(e) => setArchive(e.target.value as Format)}
                >
                  {archives.map((f) => (
                    <option key={f} value={f}>
                      {targetLabel(t, f)}
                    </option>
                  ))}
                </select>
              </div>
            )}
          </>
        )}
      </main>

      {jobs.length > 0 && (
        <footer className="flex flex-col gap-3 border-t border-neutral-300 px-6 py-3 dark:border-neutral-700">
          <OptionsBar jobs={jobs} chosen={chosen} draft={draft} onDraft={setDraft} run={run} reload={reload} />
          <div className="flex flex-wrap items-center gap-3">
            <OutputFolder dir={outputDir} run={run} />
            <div className="ml-auto flex items-center gap-3">
              <p role="status" className="text-sm">
                {active.length > 0 ? t.processing(active.length) : done + failed > 0 && t.summary(done, failed)}
              </p>
              {active.length > 1 && (
                <button type="button" className={button} onClick={() => run(cancelJobs(active.map((j) => j.id)))}>
                  {t.cancelAll}
                </button>
              )}
              <button type="button" className={primary} disabled={requests.length === 0} onClick={start}>
                {t.convert(requests.length)}
              </button>
            </div>
          </div>
        </footer>
      )}
    </>
  );
}
