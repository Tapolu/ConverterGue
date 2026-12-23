import { useState } from "react";
import type { Job } from "./bindings";
import { useT } from "./i18n";
import { savePreset } from "./ipc";
import { type Chosen, type Draft, isImage, optionsFor, targetOf } from "./jobs";
import { button, field } from "./ui";
import type { Run } from "./useQueue";

interface Props {
  jobs: Job[];
  chosen: Chosen;
  draft: Draft;
  onDraft: (draft: Draft) => void;
  run: Run;
  reload: () => Promise<void>;
}

const label = "flex items-center gap-2 text-sm";

function Side({ text, value, onChange }: { text: string; value: number | undefined; onChange: (n?: number) => void }) {
  const t = useT();
  return (
    <label className={label}>
      {text}
      <input
        type="number"
        min={1}
        step={1}
        placeholder={t.pixels}
        className={`${field} w-24`}
        value={value ?? ""}
        onChange={(e) => {
          const n = Math.trunc(e.target.valueAsNumber);
          onChange(n >= 1 && n <= 100_000 ? n : undefined);
        }}
      />
    </label>
  );
}

/** Hanya menampilkan opsi yang berpengaruh pada tujuan yang sedang dipilih. */
export function OptionsBar({ jobs, chosen, draft, onDraft, run, reload }: Props) {
  const t = useT();
  const [name, setName] = useState<string>();
  const picked = jobs.flatMap((job) => {
    const target = targetOf(job, chosen);
    return target ? [{ target, input: job.detection?.format }] : [];
  });
  const [first] = picked;
  if (!first) return null;

  const set = (change: Partial<Draft>) => onDraft({ ...draft, ...change });
  const single = picked.every((p) => p.target === first.target);
  const input = picked.some((p) => p.input === "csv") ? "csv" : first.input;

  const save = () => {
    run(savePreset(name ?? "", first.target, optionsFor(first.target, input, draft)).then(() => {
      setName(undefined);
      return reload();
    }));
  };

  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
      {picked.some((p) => p.target === "jpeg") && (
        <label className={label}>
          {t.quality}
          <input
            type="range"
            min={1}
            max={100}
            className="accent-green-700"
            value={draft.quality}
            onChange={(e) => set({ quality: e.target.valueAsNumber })}
          />
          <output className="w-8 tabular-nums">{draft.quality}</output>
        </label>
      )}
      {picked.some((p) => isImage(p.target)) && (
        <>
          <Side text={t.maxWidth} value={draft.width} onChange={(width) => set({ width })} />
          <Side text={t.maxHeight} value={draft.height} onChange={(height) => set({ height })} />
        </>
      )}
      {picked.some((p) => p.target === "csv" || p.input === "csv") && (
        <label className={label}>
          {t.delimiter}
          <select className={field} value={draft.delimiter} onChange={(e) => set({ delimiter: e.target.value })}>
            <option value=",">{t.comma}</option>
            <option value=";">{t.semicolon}</option>
            <option value={"\t"}>{t.tab}</option>
          </select>
        </label>
      )}
      {picked.some((p) => p.target === "csv") && (
        <label className={label}>
          <input
            type="checkbox"
            className="accent-green-700"
            checked={draft.safeCsv}
            onChange={(e) => set({ safeCsv: e.target.checked })}
          />
          {t.safeCsv}
        </label>
      )}
      {single &&
        (name === undefined ? (
          <button type="button" className={button} onClick={() => setName("")}>
            {t.savePreset}
          </button>
        ) : (
          <form
            className="flex items-center gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <input
              className={`${field} w-40`}
              aria-label={t.presetName}
              placeholder={t.presetName}
              maxLength={60}
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setName(undefined)}
            />
            <button type="submit" className={button} disabled={!name.trim()}>
              {t.save}
            </button>
            <button type="button" className={button} onClick={() => setName(undefined)}>
              {t.cancel}
            </button>
          </form>
        ))}
    </div>
  );
}
