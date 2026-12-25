import { useCallback, useContext, useState } from "react";
import type { Format, Job, Preset, Route } from "./bindings";
import { formatLabel, targetLabel, useT } from "./i18n";
import { type Kind, KindIcon, Logo, kindOf } from "./icons";
import { cancelJobs, packJobs, pickFiles, removeJobs, revealOutput, saveOutput, startJobs } from "./ipc";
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
  mergeTargets,
  requestKey,
  targetOf,
} from "./jobs";
import { OptionsBar } from "./OptionsBar";
import { OutputFolder } from "./OutputFolder";
import { Android } from "./platform";
import { button, column, field, muted, panel, primary } from "./ui";
import type { Run } from "./useQueue";

const KIND_ORDER: Kind[] = ["image", "document", "video", "audio", "data", "text", "archive"];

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
  const android = useContext(Android);
  const [saved, setSaved] = useState<number[]>([]);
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
  const kinds = KIND_ORDER.map(
    (kind) => [kind, [...new Set(routes.map((r) => r.input))].filter((f) => kindOf(f) === kind)] as const,
  ).filter(([, formats]) => formats.length > 0);
  const merges = mergeTargets(packable, routes.filter((r) => r.operation === "pack").map((r) => r.output));
  // PDF bisa hilang dari pilihan setelah file selain gambar ditambahkan.
  const merge: Format = merges.includes(archive) ? archive : "zip";

  // Identitasnya harus tetap, supaya JobRow yang tidak berubah dilewati.
  const setTarget = useCallback((id: number, target: Format) => setChosen((now) => ({ ...now, [id]: target })), []);
  const cancel = useCallback((id: number) => run(cancelJobs([id])), [run]);
  const remove = useCallback((id: number) => run(removeJobs([id])), [run]);
  const reveal = useCallback(
    (id: number) =>
      run(android ? saveOutput(id).then((ok) => void (ok && setSaved((now) => [...now, id]))) : revealOutput(id)),
    [run, android],
  );

  const start = () => {
    setSent((now) => ({ ...now, ...Object.fromEntries(requests.map((r) => [r.id, requestKey(r, outputDir)])) }));
    // Hasil yang baru belum disimpan.
    setSaved((now) => now.filter((id) => !requests.some((r) => r.id === id)));
    run(startJobs(requests));
  };

  const applyPreset = (preset: Preset | undefined) => {
    if (!preset) return;
    setDraft({ ...DEFAULTS, ...preset.options });
    setChosen((now) => chooseAll(jobs, preset.target, now));
  };

  const options = <OptionsBar jobs={jobs} chosen={chosen} draft={draft} onDraft={setDraft} run={run} reload={reload} />;

  return (
    <>
      <main
        className={`min-h-0 flex-1 overflow-y-auto px-3 py-3 ${dragging && jobs.length > 0 ? "bg-wash outline-2 -outline-offset-8 outline-dashed outline-accent" : ""}`}
      >
        {jobs.length === 0 ? (
          <div
            className={`${panel} ${column} flex min-h-full flex-col justify-center gap-8 border-2! border-dashed! px-8 py-8 phone:gap-6 phone:px-4 phone:py-6 ${dragging ? "border-accent!" : "border-edge/50!"}`}
          >
            <div>
              <Logo className="mb-4 size-16" />
              <p className="text-2xl font-semibold tracking-tight text-balance">{android ? t.android.pickHint : dragging ? t.dropHere : t.dropHint}</p>
              <p className={`mt-1 ${muted}`}>{android ? t.android.local : t.local}</p>
              <div className="mt-5 flex items-center gap-2 phone:*:flex-1">
                <button type="button" className={primary} onClick={() => run(pickFiles())}>
                  {t.pickFiles}
                </button>
                {!android && (
                  <button type="button" className={`${button} h-9`} onClick={() => run(pickFiles(true))}>
                    {t.pickFolder}
                  </button>
                )}
              </div>
            </div>
            <div>
              <ul className="grid gap-x-8 gap-y-3 sm:grid-cols-2">
                {kinds.map(([kind, formats]) => (
                  <li key={kind} className="card flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm">
                    <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-wash text-accent">
                      <KindIcon kind={kind} />
                    </span>
                    <span>
                      <span className="font-medium">{t.kinds[kind]}</span>
                      <span className="block text-soft">{formats.map((f) => formatLabel(t, f)).join(", ")}</span>
                    </span>
                  </li>
                ))}
              </ul>
              {!android && routes.length > 0 && <p className={`mt-4 ${muted}`}>{t.mediaHint}</p>}
            </div>
          </div>
        ) : (
          <div className={column}>
            <div className={`${panel} flex flex-wrap items-center gap-2 p-2 phone:grid phone:grid-cols-2`}>
              <button type="button" className={button} onClick={() => run(pickFiles())}>
                {t.addFiles}
              </button>
              {!android && (
                <button type="button" className={button} onClick={() => run(pickFiles(true))}>
                  {t.addFolder}
                </button>
              )}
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
                className={`${button} ml-auto phone:ml-0 phone:odd:col-span-2`}
                disabled={active.length === jobs.length}
                onClick={() => run(removeJobs(jobs.map((j) => j.id)))}
              >
                {t.clearList}
              </button>
            </div>
            <ul className="mt-2">
              {jobs.map((job) => (
                <JobRow
                  key={job.id}
                  job={job}
                  target={targetOf(job, chosen)}
                  onTarget={setTarget}
                  onCancel={cancel}
                  onRemove={remove}
                  onReveal={reveal}
                  saved={saved.includes(job.id)}
                />
              ))}
            </ul>
            {packable.length > 1 && (
              <div className={`${panel} mt-2 flex w-fit items-center gap-2 p-2 phone:grid phone:w-full phone:grid-cols-[3fr_2fr]`}>
                <button
                  type="button"
                  className={button}
                  onClick={() => run(packJobs(packable.map((j) => j.id), merge))}
                >
                  {t.merge}
                </button>
                <select
                  className={field}
                  aria-label={t.mergeAs}
                  value={merge}
                  onChange={(e) => setArchive(e.target.value as Format)}
                >
                  {merges.map((f) => (
                    <option key={f} value={f}>
                      {targetLabel(t, f)}
                    </option>
                  ))}
                </select>
              </div>
            )}
          </div>
        )}
      </main>

      {jobs.length > 0 && (
        <div className="px-3 pb-3 phone:pb-2">
        <footer className={`${panel} ${column} flex flex-col gap-3 px-4 py-3 phone:px-3`}>
          {!android ? (
            options
          ) : (
            jobs.some((j) => targetOf(j, chosen)) && (
              // Dilipat supaya daftar file tetap kelihatan.
              <details>
                <summary className="cursor-pointer py-2 font-medium text-accent">{t.android.options}</summary>
                <div className="max-h-[35dvh] overflow-y-auto pt-2">{options}</div>
              </details>
            )
          )}
          <div className="flex flex-wrap items-center gap-3">
            {android ? (
              done > 0 && <p className={`w-full ${muted}`}>{t.android.unsaved}</p>
            ) : (
              <OutputFolder dir={outputDir} run={run} />
            )}
            <div className="ml-auto flex items-center gap-3 phone:w-full phone:flex-wrap phone:*:flex-1">
              <p role="status" className="text-sm empty:hidden phone:basis-full phone:text-center">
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
        </div>
      )}
    </>
  );
}
