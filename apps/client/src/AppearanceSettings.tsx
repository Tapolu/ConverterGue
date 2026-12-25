import { useState } from "react";
import type { Pattern, Settings, Template, Theme } from "./bindings";
import { useT } from "./i18n";
import { Icon } from "./icons";
import { type AppInfo, pickBackground, removeBackground } from "./ipc";
import { clampOpacity, MIN_OPACITY } from "./theme";
import { button, field, heading } from "./ui";
import type { Run } from "./useQueue";

const THEMES: Theme[] = ["system", "light", "dark"];
const TEMPLATES: Template[] = ["sage", "teal", "sky", "periwinkle", "lavender", "orchid", "rose", "coral", "amber", "slate"];
const PATTERNS: Pattern[] = ["dots", "grid", "lines", "plain"];
const tile = "block overflow-hidden rounded-lg border border-edge peer-checked:ring-2 peer-checked:ring-ink peer-checked:ring-offset-2 peer-checked:ring-offset-canvas peer-focus-visible:outline-2 peer-focus-visible:outline-offset-4 peer-focus-visible:outline-accent";

interface Props {
  info: AppInfo;
  set: (change: Partial<Settings>) => void;
  run: Run;
  reload: () => Promise<void>;
}

export function AppearanceSettings({ info, set, run, reload }: Props) {
  const t = useT();
  const { settings, backgroundImage } = info;
  // Disimpan saat slider dilepas, bukan di setiap geseran.
  const [dragged, setDragged] = useState<number>();
  const opacity = dragged ?? clampOpacity(settings.surfaceOpacity);
  const commit = () => {
    if (dragged !== undefined) set({ surfaceOpacity: dragged });
    setDragged(undefined);
  };
  const row = "flex items-center justify-between gap-3 text-sm phone:flex-col phone:items-stretch phone:gap-1";

  return (
    <section className="space-y-4">
      <h2 className={heading}>{t.appearance.title}</h2>
      <label className={row}>
        <span>{t.settings.theme}</span>
        <select className={`${field} w-48 phone:w-full`} value={settings.theme} onChange={(e) => set({ theme: e.target.value as Theme })}>
          {THEMES.map((theme) => (
            <option key={theme} value={theme}>
              {t.settings.themes[theme]}
            </option>
          ))}
        </select>
      </label>

      <fieldset>
        <legend className="text-sm">{t.appearance.template}</legend>
        <div className="mt-2 grid grid-cols-[repeat(auto-fill,minmax(5.5rem,1fr))] gap-3">
          {TEMPLATES.map((template) => (
            <label key={template} className="cursor-pointer text-sm">
              <input
                type="radio"
                name="template"
                className="peer sr-only"
                checked={settings.template === template}
                onChange={() => set({ template })}
              />
              <span data-template={template} className={`${tile} bg-bg`}>
                <span className="flex h-5 items-center justify-end bg-brand px-1.5 text-accent">
                  {settings.template === template && <Icon name="check" />}
                </span>
                <span className="block space-y-1 p-2">
                  <span className="block h-3 rounded-sm bg-canvas" />
                  <span className="ml-auto block h-3 w-1/2 rounded-sm bg-accent" />
                </span>
              </span>
              <span className="mt-1.5 block text-center peer-checked:font-semibold">{t.appearance.templates[template]}</span>
            </label>
          ))}
        </div>
      </fieldset>

      <fieldset>
        <legend className="text-sm">{t.appearance.pattern}</legend>
        <div className="mt-2 grid grid-cols-4 gap-3">
          {PATTERNS.map((pattern) => (
            <label key={pattern} className="cursor-pointer text-sm">
              <input
                type="radio"
                name="pattern"
                className="peer sr-only"
                checked={settings.pattern === pattern}
                onChange={() => set({ pattern })}
              />
              <span data-template={settings.template} data-pattern={pattern} className={`${tile} backdrop-sample h-12`} />
              <span className="mt-1.5 block text-center peer-checked:font-semibold">{t.appearance.patterns[pattern]}</span>
            </label>
          ))}
        </div>
      </fieldset>

      {info.platform !== "android" && (
        <div className={row}>
          <span>{t.appearance.image}</span>
          <span className="flex gap-2">
            <button type="button" className={button} onClick={() => run(pickBackground().then(reload))}>
              {t.appearance.pick}
            </button>
            {backgroundImage && (
              <button type="button" className={button} onClick={() => run(removeBackground().then(reload))}>
                {t.appearance.removeImage}
              </button>
            )}
          </span>
        </div>
      )}

      {info.platform !== "android" && (
        <label className={row}>
            <span>{t.appearance.opacity}</span>
            <span className="flex w-48 items-center gap-2 phone:w-full">
              <input
                type="range"
                min={MIN_OPACITY}
                max={100}
                step={5}
                className="min-w-0 flex-1 accent-accent"
                value={opacity}
                onChange={(e) => setDragged(e.target.valueAsNumber)}
                onPointerUp={commit}
                onKeyUp={commit}
                onBlur={commit}
              />
              <output className="w-10 text-right tabular-nums">{opacity}%</output>
            </span>
        </label>
      )}
    </section>
  );
}
