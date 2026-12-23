import { useEffect, useState } from "react";
import { ConvertView } from "./ConvertView";
import { HistoryView } from "./HistoryView";
import { SettingsView } from "./SettingsView";
import { LangContext, useT } from "./i18n";
import { useAppearance, useTheme } from "./theme";
import { KindIcon } from "./icons";
import { navButton, panel } from "./ui";
import { useQueue } from "./useQueue";

const PAGES = ["convert", "history", "settings"] as const;
type Page = (typeof PAGES)[number];

function Nav({ page, onPage }: { page: Page; onPage: (page: Page) => void }) {
  const t = useT();
  return (
    <header className={`${panel} mx-3 mt-3 flex items-center gap-3 px-3 py-2`}>
      <span className="grid size-8 place-items-center rounded-lg bg-linear-to-br from-accent to-accent-hover text-on-accent shadow-md">
        <KindIcon kind="data" />
      </span>
      <span aria-hidden="true" className="font-semibold tracking-tight">
        ConverterGue
      </span>
      <nav aria-label={t.nav.label} className="ml-auto flex gap-1 rounded-xl bg-hover/70 p-1">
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
      <div className={`bg bg-${info?.settings.background ?? "plain"} flex h-screen flex-col text-sm text-ink`}>
        <h1 className="sr-only">ConverterGue</h1>
        <Nav page={page} onPage={setPage} />
        {error && (
          <p role="alert" className={`${panel} mx-3 mt-3 px-4 py-2 text-sm font-medium text-danger`}>
            {error}
          </p>
        )}
        {/* Tetap terpasang supaya pilihan tujuan tidak hilang saat pindah halaman. */}
        <div hidden={page !== "convert"} className={page === "convert" ? "flex min-h-0 flex-1 flex-col" : undefined}>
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
        {page === "history" && info && <HistoryView enabled={info.settings.historyDays > 0} run={run} />}
        {page === "settings" && info && <SettingsView info={info} presets={presets} run={run} reload={reload} />}
      </div>
    </LangContext>
  );
}
