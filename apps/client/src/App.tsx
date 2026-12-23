import { useState } from "react";
import type { Format } from "./bindings";
import { cancelJobs, pickFiles, pickOutputDir, removeJobs, resetOutputDir, revealOutput, startJobs } from "./ipc";
import { JobRow } from "./JobRow";
import { type Settings, buildRequests, commonTargets, isActive, requestKey, targetOf } from "./jobs";
import { button, field, muted, primary } from "./ui";
import { useQueue } from "./useQueue";

export function App() {
  const { info, snapshot, dragging, error, run } = useQueue();
  const [chosen, setChosen] = useState<Record<number, Format>>({});
  const [settings, setSettings] = useState<Settings>({ quality: 85, delimiter: "," });

  const [sent, setSent] = useState<Record<number, string>>({});

  const jobs = snapshot?.jobs ?? [];
  const outputDir = snapshot?.outputDir ?? null;
  const requests = buildRequests({ jobs, outputDir }, chosen, settings, sent);
  const active = jobs.filter(isActive);
  const done = jobs.filter((j) => j.state === "completed").length;
  const failed = jobs.filter((j) => j.state === "failed").length;
  const targets = commonTargets(jobs);
  const usesJpeg = jobs.some((j) => targetOf(j, chosen) === "jpeg");
  const usesCsv = jobs.some((j) => {
    const target = targetOf(j, chosen);
    return target === "csv" || (target && j.detection?.format === "csv");
  });
  const inputs = [...new Set(info?.routes.map((r) => r.input.toUpperCase()))];

  const start = () => {
    setSent((now) => ({ ...now, ...Object.fromEntries(requests.map((r) => [r.id, requestKey(r, outputDir)])) }));
    run(startJobs(requests));
  };

  const setAll = (target: Format) =>
    setChosen((now) => ({
      ...now,
      ...Object.fromEntries(jobs.filter((j) => !isActive(j) && j.routes.length > 0).map((j) => [j.id, target])),
    }));

  return (
    <div className="flex h-screen flex-col bg-white text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
      <main
        className={`min-h-0 flex-1 overflow-y-auto px-6 py-5 ${dragging ? "bg-green-50 outline-2 -outline-offset-8 outline-dashed outline-green-700 dark:bg-green-950 dark:outline-green-400" : ""}`}
      >
        <h1 className="sr-only">ConverterGue</h1>
        {error && (
          <p role="alert" className="mb-4 rounded-md bg-red-50 px-3 py-2 text-red-900 dark:bg-red-950 dark:text-red-100">
            {error}
          </p>
        )}

        {jobs.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
            <p className="text-lg font-medium">{dragging ? "Lepaskan file di sini" : "Tarik file ke jendela ini"}</p>
            <button type="button" className={primary} onClick={() => run(pickFiles())}>
              Pilih file
            </button>
            {inputs.length > 0 && <p className={muted}>{inputs.join(", ")}. File diproses di komputer ini.</p>}
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-3">
              <button type="button" className={button} onClick={() => run(pickFiles())}>
                Tambah file
              </button>
              {jobs.length > 1 && targets.length > 0 && (
                <select
                  className={field}
                  aria-label="Format tujuan untuk semua file"
                  value=""
                  onChange={(e) => setAll(e.target.value as Format)}
                >
                  <option value="" disabled>
                    Ubah semua ke…
                  </option>
                  {targets.map((t) => (
                    <option key={t} value={t}>
                      {t.toUpperCase()}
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
                Kosongkan daftar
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
          </>
        )}
      </main>

      {jobs.length > 0 && (
        <footer className="flex flex-wrap items-center gap-x-6 gap-y-3 border-t border-neutral-300 px-6 py-3 dark:border-neutral-700">
          <div className="flex min-w-0 items-center gap-2 text-sm">
            <span className="max-w-64 truncate" title={outputDir ?? undefined}>
              Simpan ke: {outputDir ?? "folder file asal"}
            </span>
            <button type="button" className={button} onClick={() => run(pickOutputDir())}>
              Ganti
            </button>
            {outputDir && (
              <button type="button" className={button} onClick={() => run(resetOutputDir())}>
                Pakai folder asal
              </button>
            )}
          </div>
          {usesJpeg && (
            <label className="flex items-center gap-2 text-sm">
              Kualitas JPEG
              <input
                type="range"
                min={1}
                max={100}
                className="accent-green-700"
                value={settings.quality}
                onChange={(e) => setSettings((s) => ({ ...s, quality: e.target.valueAsNumber }))}
              />
              <output className="w-8 tabular-nums">{settings.quality}</output>
            </label>
          )}
          {usesCsv && (
            <label className="flex items-center gap-2 text-sm">
              Pemisah CSV
              <select
                className={field}
                value={settings.delimiter}
                onChange={(e) => setSettings((s) => ({ ...s, delimiter: e.target.value }))}
              >
                <option value=",">Koma</option>
                <option value=";">Titik koma</option>
                <option value={"\t"}>Tab</option>
              </select>
            </label>
          )}
          <div className="ml-auto flex items-center gap-3">
            <p role="status" className="text-sm">
              {active.length > 0
                ? `${active.length} file diproses`
                : done + failed > 0 && `${done} selesai${failed > 0 ? `, ${failed} gagal` : ""}`}
            </p>
            {active.length > 1 && (
              <button type="button" className={button} onClick={() => run(cancelJobs(active.map((j) => j.id)))}>
                Batalkan semua
              </button>
            )}
            <button
              type="button"
              className={primary}
              disabled={requests.length === 0}
              onClick={start}
            >
              {requests.length > 1 ? `Konversi ${requests.length} file` : "Konversi"}
            </button>
          </div>
        </footer>
      )}
    </div>
  );
}
