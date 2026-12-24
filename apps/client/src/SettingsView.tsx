import { AppearanceSettings } from "./AppearanceSettings";
import type { Lang, Preset, Settings } from "./bindings";
import { targetLabel, useT } from "./i18n";
import { type AppInfo, deletePreset, saveSettings } from "./ipc";
import { MediaSettings } from "./MediaSettings";
import { Logo } from "./icons";
import { button, field, heading, muted } from "./ui";
import type { Run } from "./useQueue";

const DAYS = [0, 7, 30, 90, 365];

interface Props {
  info: AppInfo;
  presets: Preset[];
  run: Run;
  reload: () => Promise<void>;
}

export function SettingsView({ info, presets, run, reload, focusMedia }: Props & { focusMedia: boolean }) {
  const t = useT();
  const { settings } = info;
  const set = (change: Partial<Settings>) => run(saveSettings({ ...settings, ...change }).then(reload));
  const days = DAYS.includes(settings.historyDays) ? DAYS : [...DAYS, settings.historyDays];
  const row = "flex items-center justify-between gap-3 text-sm phone:flex-col phone:items-stretch phone:gap-1";

  return (
    <main className="min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex max-w-5xl flex-col gap-3 p-3 *:card *:rounded-lg *:p-5">
      {info.storageError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {t.settings.storage} {info.storageError}
        </p>
      )}
      <div className="space-y-3">
        <label className={row}>
          <span>{t.settings.language}</span>
          <select className={`${field} w-48 phone:w-full`} value={settings.lang} onChange={(e) => set({ lang: e.target.value as Lang })}>
            <option value="id">Bahasa Indonesia</option>
            <option value="en">English</option>
          </select>
        </label>
        <label className={row}>
          <span>{t.settings.keep}</span>
          <select
            className={`${field} w-48 phone:w-full`}
            aria-describedby="keep-help"
            value={settings.historyDays}
            onChange={(e) => set({ historyDays: Number(e.target.value) })}
          >
            {days.map((d) => (
              <option key={d} value={d}>
                {t.settings.days(d)}
              </option>
            ))}
          </select>
        </label>
        <p id="keep-help" className={`max-w-prose ${muted}`}>
          {t.settings.keepHelp}
        </p>
      </div>

      <AppearanceSettings info={info} set={set} run={run} reload={reload} />

      {info.platform !== "android" && <MediaSettings run={run} platform={info.platform} focus={focusMedia} />}

      <section>
        <h2 className={heading}>{t.settings.presets}</h2>
        {presets.length === 0 ? (
          <p className={`mt-1 ${muted}`}>{t.settings.noPresets}</p>
        ) : (
          <ul className="mt-1 divide-y divide-line">
            {presets.map((p) => (
              <li key={p.id} className="flex items-center gap-3 py-2">
                <span className="min-w-0 flex-1 truncate">{p.name}</span>
                <span className={muted}>{[targetLabel(t, p.target), ...details(p, t)].join(", ")}</span>
                <button
                  type="button"
                  className={button}
                  aria-label={t.settings.deletePreset(p.name)}
                  onClick={() => run(deletePreset(p.id).then(reload))}
                >
                  {t.remove}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section>
        <h2 className={heading}>{t.settings.about}</h2>
        <div className="mt-2 flex items-center gap-3">
          <Logo className="size-12" />
          <p className={muted}>{t.settings.version(info.version)}</p>
        </div>
        {info.platform !== "android" && (
          <button type="button" className={`${button} mt-2`} onClick={() => set({ onboarded: false })}>
            {t.welcome.again}
          </button>
        )}
      </section>
      </div>
    </main>
  );
}

function details({ options: o }: Preset, t: ReturnType<typeof useT>): string[] {
  const separators: Record<string, string> = { ",": t.comma, ";": t.semicolon, "\t": t.tab };
  return [
    o.quality !== undefined && `${t.quality} ${o.quality}`,
    o.width !== undefined && `${t.maxWidth} ${o.width}`,
    o.height !== undefined && `${t.maxHeight} ${o.height}`,
    o.delimiter !== undefined && (separators[o.delimiter] ?? o.delimiter),
    o.safeCsv && t.safeCsv,
    o.videoQuality && `${t.videoQuality} ${t.videoQualities[o.videoQuality]}`,
    o.audioKbps !== undefined && `${o.audioKbps} kbps`,
  ].filter((s) => typeof s === "string");
}
