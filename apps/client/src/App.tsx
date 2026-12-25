import { useCallback, useContext, useEffect, useState } from "react";
import { ConvertView } from "./ConvertView";
import { HistoryView } from "./HistoryView";
import { SettingsView } from "./SettingsView";
import { LangContext, useT } from "./i18n";
import { useAppearance, useTheme } from "./theme";
import { Logo } from "./icons";
import { column, navButton, panel } from "./ui";
import { useQueue } from "./useQueue";
import { Android } from "./platform";
import { ErrorHelp, OpenMedia } from "./ErrorHelp";
import { saveSettings } from "./ipc";
import { Welcome } from "./Welcome";

const PAGES = ["convert", "history", "settings"] as const;
type Page = (typeof PAGES)[number];

interface NavProps {
  page: Page;
  onPage: (page: Page) => void;
}

function Tabs({ page, onPage, className, button }: NavProps & { className: string; button: string }) {
  const t = useT();
  return (
    <nav aria-label={t.nav.label} className={className}>
      {PAGES.map((p) => (
        <button
          key={p}
          type="button"
          className={button}
          aria-current={p === page ? "page" : undefined}
          onClick={() => onPage(p)}
        >
          {t.nav[p]}
        </button>
      ))}
    </nav>
  );
}

/** Di HP halaman dipilih dari bawah, supaya terjangkau ibu jari. */
function Header({ page, onPage }: NavProps) {
  const android = useContext(Android);
  return (
    <header className="border-b border-accent/30 bg-brand px-3 pt-[max(0.625rem,env(safe-area-inset-top))] pb-2.5 phone:pt-[calc(env(safe-area-inset-top)+0.5rem)]">
      <div className={`${column} flex flex-wrap items-center gap-x-3 gap-y-2`}>
      <Logo className="size-8" />
      <span aria-hidden="true" className="font-semibold tracking-tight">
        ConverterGue
      </span>
      {!android && <Tabs page={page} onPage={onPage} className="ml-auto flex gap-1" button={navButton} />}
      </div>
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
  // Panduan awal hanya soal FFmpeg, yang tidak ada di Android.
  const android = info?.platform === "android";
  const welcome = info !== undefined && !android && !info.settings.onboarded;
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
      <Android value={android}>
      <OpenMedia value={openMedia}>
        <div data-platform={info?.platform} className="backdrop flex h-dvh flex-col text-sm text-ink">
          <h1 className="sr-only">ConverterGue</h1>
          {!welcome && <Header page={page} onPage={goTo} />}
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
          {android && (
            <Tabs
              page={page}
              onPage={goTo}
              className="grid grid-cols-3 gap-1 border-t border-accent/30 bg-brand px-2 pt-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))]"
              button={`${navButton} phone:h-12`}
            />
          )}
        </div>
      </OpenMedia>
      </Android>
    </LangContext>
  );
}
