import { useState } from "react";
import type { Accent, Background, Settings, Theme } from "./bindings";
import { useT } from "./i18n";
import { Icon } from "./icons";
import { type AppInfo, pickBackground, removeBackground } from "./ipc";
import { clampOpacity, MIN_OPACITY } from "./theme";
import { button, field, heading } from "./ui";
import type { Run } from "./useQueue";

const THEMES: Theme[] = ["system", "light", "dark"];
const BACKGROUNDS: Background[] = ["aurora", "dusk", "ocean", "forest", "blueprint", "dots", "plain"];
const ACCENTS: Record<Accent, string> = {
  green: "bg-green-700",
  blue: "bg-blue-700",
  violet: "bg-violet-700",
  orange: "bg-orange-700",
  rose: "bg-rose-700",
};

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
  const opacity = dragged ?? clampOpacity(settings.panelOpacity);
  const commit = () => {
    if (dragged !== undefined) set({ panelOpacity: dragged });
    setDragged(undefined);
  };
  const row = "flex items-center justify-between gap-3 text-sm";
  const tiles = backgroundImage ? [...BACKGROUNDS, "image" as const] : BACKGROUNDS;

  return (
    <section className="space-y-4">
      <h2 className={heading}>{t.appearance.title}</h2>
      <label className={row}>
        <span>{t.settings.theme}</span>
        <select className={`${field} w-48`} value={settings.theme} onChange={(e) => set({ theme: e.target.value as Theme })}>
          {THEMES.map((theme) => (
            <option key={theme} value={theme}>
              {t.settings.themes[theme]}
            </option>
          ))}
        </select>
      </label>

      <fieldset>
        <legend className="text-sm">{t.appearance.background}</legend>
        <div className="mt-2 grid grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] gap-3">
          {tiles.map((bg) => (
            <label key={bg} className="group cursor-pointer text-center text-sm">
              <input
                type="radio"
                name="background"
                className="peer sr-only"
                checked={settings.background === bg}
                onChange={() => set({ background: bg })}
              />
              <span
                className={`bg bg-${bg} block h-16 rounded-xl border border-line shadow-sm transition-transform group-hover:-translate-y-0.5 peer-checked:ring-2 peer-checked:ring-accent peer-checked:ring-offset-2 peer-checked:ring-offset-canvas peer-focus-visible:outline-2 peer-focus-visible:outline-offset-4 peer-focus-visible:outline-accent`}
              />
              <span className="mt-1.5 block peer-checked:font-semibold">{t.appearance.backgrounds[bg]}</span>
            </label>
          ))}
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <button type="button" className={button} onClick={() => run(pickBackground().then(reload))}>
            {t.appearance.pick}
          </button>
          {backgroundImage && (
            <button type="button" className={button} onClick={() => run(removeBackground().then(reload))}>
              {t.appearance.removeImage}
            </button>
          )}
        </div>
      </fieldset>

      <fieldset className={row}>
        <legend className="float-left">{t.appearance.accent}</legend>
        <div className="flex gap-3">
          {(Object.keys(ACCENTS) as Accent[]).map((accent) => (
            <label key={accent} className="cursor-pointer" title={t.appearance.accents[accent]}>
              <input
                type="radio"
                name="accent"
                className="peer sr-only"
                aria-label={t.appearance.accents[accent]}
                checked={settings.accent === accent}
                onChange={() => set({ accent })}
              />
              <span
                className={`grid size-7 place-items-center rounded-full text-white shadow-sm ${ACCENTS[accent]} peer-checked:ring-2 peer-checked:ring-ink peer-checked:ring-offset-2 peer-checked:ring-offset-canvas peer-focus-visible:outline-2 peer-focus-visible:outline-offset-4 peer-focus-visible:outline-accent`}
              >
                {settings.accent === accent && <Icon name="check" />}
              </span>
            </label>
          ))}
        </div>
      </fieldset>

      <label className={row}>
        <span>{t.appearance.opacity}</span>
        <span className="flex w-48 items-center gap-2">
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
    </section>
  );
}
