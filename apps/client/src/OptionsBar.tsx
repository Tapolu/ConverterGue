import { useState } from "react";
import type { Job, VideoQuality } from "./bindings";
import { useT } from "./i18n";
import { savePreset } from "./ipc";
import { type Chosen, type Draft, hasBitrate, isPages, isSized, isVideo, optionsFor, targetOf } from "./jobs";
import { button, field, input as textField } from "./ui";
import type { Run } from "./useQueue";

interface Props {
  jobs: Job[];
  chosen: Chosen;
  draft: Draft;
  onDraft: (draft: Draft) => void;
  run: Run;
  reload: () => Promise<void>;
}

const QUALITIES: VideoQuality[] = ["small", "medium", "high"];
const BITRATES = [96, 128, 192, 256, 320];
const DPIS = [72, 150, 300, 600];

const label = "flex items-center gap-2 text-sm phone:justify-between";

function Side({ text, value, onChange }: { text: string; value: number | undefined; onChange: (n?: number) => void }) {
  const t = useT();
  return (
    <label className={`${label} phone:flex-col phone:items-stretch phone:gap-1`}>
      {text}
      <input
        type="number"
        min={1}
        step={1}
        placeholder={t.pixels}
        className={`${textField} w-20 phone:w-full`}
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
  // Preset menyimpan satu set opsi; DPI dan lebar/tinggi tidak bisa berlaku bersamaan.
  const mixed = picked.some((p) => isPages(p.input, p.target)) && picked.some((p) => isSized(p.input, p.target));
  const single = !mixed && picked.every((p) => p.target === first.target);
  const input = picked.some((p) => p.input === "csv") ? "csv" : first.input;

  const save = () => {
    run(savePreset(name ?? "", first.target, optionsFor(first.target, input, draft)).then(() => {
      setName(undefined);
      return reload();
    }));
  };

  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2 phone:flex-col phone:items-stretch phone:gap-y-3">
      {picked.some((p) => p.target === "jpeg") && (
        <label className={label}>
          {t.quality}
          <input
            type="range"
            min={1}
            max={100}
            className="accent-accent phone:h-8 phone:min-w-0 phone:flex-1"
            value={draft.quality}
            onChange={(e) => set({ quality: e.target.valueAsNumber })}
          />
          <output className="w-8 tabular-nums">{draft.quality}</output>
        </label>
      )}
      {picked.some((p) => isVideo(p.target)) && (
        <label className={label}>
          {t.videoQuality}
          <select
            className={field}
            value={draft.videoQuality ?? ""}
            onChange={(e) => set({ videoQuality: (e.target.value || undefined) as VideoQuality | undefined })}
          >
            <option value="">{t.auto}</option>
            {QUALITIES.map((q) => (
              <option key={q} value={q}>
                {t.videoQualities[q]}
              </option>
            ))}
          </select>
        </label>
      )}
      {picked.some((p) => hasBitrate(p.target)) && (
        <label className={label}>
          {t.bitrate}
          <select
            className={field}
            value={draft.audioKbps ?? ""}
            onChange={(e) => set({ audioKbps: Number(e.target.value) || undefined })}
          >
            <option value="">{t.auto}</option>
            {[...new Set([...BITRATES, ...(draft.audioKbps ? [draft.audioKbps] : [])])].map((k) => (
              <option key={k} value={k}>
                {k} kbps
              </option>
            ))}
          </select>
        </label>
      )}
      {picked.some((p) => isPages(p.input, p.target)) && (
        <label className={label}>
          {t.dpi}
          <select
            className={field}
            value={draft.dpi ?? ""}
            onChange={(e) => set({ dpi: Number(e.target.value) || undefined })}
          >
            <option value="">{t.auto}</option>
            {[...new Set([...DPIS, ...(draft.dpi ? [draft.dpi] : [])])].map((n) => (
              <option key={n} value={n}>
                {n} DPI
              </option>
            ))}
          </select>
        </label>
      )}
      {picked.some((p) => isSized(p.input, p.target)) && (
        <div className="flex flex-wrap gap-x-5 gap-y-2 phone:grid phone:grid-cols-2 phone:gap-x-3">
          <Side text={t.maxWidth} value={draft.width} onChange={(width) => set({ width })} />
          <Side text={t.maxHeight} value={draft.height} onChange={(height) => set({ height })} />
        </div>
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
            className="size-4 accent-accent"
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
            className="flex items-center gap-2 phone:flex-wrap phone:*:flex-1"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <input
              className={`${textField} w-40 phone:basis-full`}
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
