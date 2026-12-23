import { useEffect, useState } from "react";
import { ConvertView } from "./ConvertView";
import { HistoryView } from "./HistoryView";
import { SettingsView } from "./SettingsView";
import { LangContext, useT } from "./i18n";
import { useTheme } from "./theme";
import { navButton } from "./ui";
import { useQueue } from "./useQueue";

const PAGES = ["convert", "history", "settings"] as const;
type Page = (typeof PAGES)[number];

function Nav({ page, onPage }: { page: Page; onPage: (page: Page) => void }) {
  const t = useT();
  return (
    <nav aria-label={t.nav.label} className="flex gap-1 border-b border-neutral-300 px-5 py-2 dark:border-neutral-700">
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
  );
}

export function App() {
  const { info, presets, snapshot, dragging, error, run, reload } = useQueue();
  const [page, setPage] = useState<Page>("convert");
  const lang = info?.settings.lang ?? "id";
  useTheme(info?.settings.theme ?? "system");

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  // File yang dilepas selalu masuk daftar konversi, jadi tampilkan halamannya.
  useEffect(() => {
    if (dragging) setPage("convert");
  }, [dragging]);

  return (
    <LangContext value={lang}>
      <div className="flex h-screen flex-col bg-white text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
        <h1 className="sr-only">ConverterGue</h1>
        <Nav page={page} onPage={setPage} />
        {error && (
          <p role="alert" className="bg-red-50 px-6 py-2 text-red-900 dark:bg-red-950 dark:text-red-100">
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
