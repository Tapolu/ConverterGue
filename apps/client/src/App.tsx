import { useCallback, useEffect, useState } from "react";
import { ConvertView } from "./ConvertView";
import { HistoryView } from "./HistoryView";
import { SettingsView } from "./SettingsView";
import { LangContext, useT } from "./i18n";
import { useAppearance, useTheme } from "./theme";
import { KindIcon } from "./icons";
import { navButton, panel } from "./ui";
import { useQueue } from "./useQueue";
import { ErrorHelp, OpenMedia } from "./ErrorHelp";
import { saveSettings } from "./ipc";
import { Welcome } from "./Welcome";

const PAGES = ["convert", "history", "settings"] as const;
type Page = (typeof PAGES)[number];

function Nav({ page, onPage }: { page: Page; onPage: (page: Page) => void }) {
  const t = useT();
  return (
    <header className="flex items-center gap-3 border-b border-accent/30 bg-brand px-4 py-2.5">
      <span className="grid size-8 place-items-center rounded-lg bg-accent text-on-accent">
        <KindIcon kind="data" />
      </span>
      <span aria-hidden="true" className="font-semibold tracking-tight">
        ConverterGue
      </span>
      <nav aria-label={t.nav.label} className="ml-auto flex gap-1">
      {PAGES.map((p) => (
        <button
          key={p}
          type="button"
          className={navButton}
          aria-current={p === page ? "page" : undefined}
          onClick={() => onPage(p)}
        >
          {t.nav[p]}
        </button>
      ))}
      </nav>
    </header>
  );
}

export function App() {
  const { info, presets, snapshot, dragging, error, run, reload } = useQueue();
  const [page, setPage] = useState<Page>("convert");
  const [focusMedia, setFocusMedia] = useState(false);
  const goTo = useCallback((next: Page) => {
    setFocusMedia(false);
    setPage(next);
  }, []);
  const openMedia = useCallback(() => {
    setFocusMedia(true);
    setPage("settings");
  }, []);
  const welcome = info !== undefined && !info.settings.onboarded;
  const lang = info?.settings.lang ?? "id";
  useTheme(info?.settings.theme ?? "system");
  useAppearance(info?.settings, info?.backgroundImage);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  // File yang dilepas selalu masuk daftar konversi, jadi tampilkan halamannya.
  useEffect(() => {
    if (dragging) setPage("convert");
  }, [dragging]);

  return (
    <LangContext value={lang}>
      <OpenMedia value={openMedia}>
        <div className="backdrop flex h-screen flex-col text-sm text-ink">
          <h1 className="sr-only">ConverterGue</h1>
          {!welcome && <Nav page={page} onPage={goTo} />}
          {error && (
            <p role="alert" className={`${panel} mx-3 mt-3 flex flex-wrap items-center gap-x-3 px-4 py-2 text-sm font-medium text-danger`}>
              {error.message}
              {error.code && <ErrorHelp key={error.message} code={error.code} />}
            </p>
          )}
          {welcome && (
            <Welcome
              info={info}
              run={run}
              onDone={() => run(saveSettings({ ...info.settings, onboarded: true }).then(reload))}
            />
          )}
          {/* Tetap terpasang supaya pilihan tujuan tidak hilang saat pindah halaman. */}
          <div hidden={welcome || page !== "convert"} className={!welcome && page === "convert" ? "flex min-h-0 flex-1 flex-col" : undefined}>
            <ConvertView
              jobs={snapshot?.jobs ?? []}
              outputDir={snapshot?.outputDir ?? null}
              routes={info?.routes ?? []}
              presets={presets}
              dragging={dragging}
              run={run}
              reload={reload}
            />
          </div>
          {!welcome && page === "history" && info && <HistoryView enabled={info.settings.historyDays > 0} run={run} />}
          {!welcome && page === "settings" && info && (
            <SettingsView info={info} presets={presets} run={run} reload={reload} focusMedia={focusMedia} />
          )}
        </div>
      </OpenMedia>
    </LangContext>
  );
}
