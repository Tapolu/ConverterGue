import { useContext, useEffect, useState } from "react";
import type { HistoryItem, JobState } from "./bindings";
import { ErrorHelp } from "./ErrorHelp";
import { useT } from "./i18n";
import { Android } from "./platform";
import { Icon, Logo } from "./icons";
import { clearHistory, getHistory, revealHistory } from "./ipc";
import { formatBytes } from "./jobs";
import { button, column, field, link, muted, panel } from "./ui";
import type { Run } from "./useQueue";

const FILTERS: JobState[] = ["completed", "failed", "cancelled"];

export function HistoryView({ enabled, run }: { enabled: boolean; run: Run }) {
  const t = useT();
  const android = useContext(Android);
  const [items, setItems] = useState<HistoryItem[]>();
  const [filter, setFilter] = useState<JobState | "all">("all");
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    let live = true;
    run(getHistory().then((next) => live && setItems(next)));
    return () => {
      live = false;
    };
  }, [run]);

  const clear = () => {
    setConfirming(false);
    run(clearHistory().then(() => setItems([])));
  };

  if (!items) return <main className="flex-1" />;
  if (items.length === 0) {
    return (
      <main className="flex-1 p-3">
        <div className={`${panel} ${column} flex items-center gap-3 px-4 py-4`}>
          <Logo className="size-10" />
          <p className={muted}>{enabled ? t.history.empty : t.history.off}</p>
        </div>
      </main>
    );
  }
  const shown = items.filter((i) => filter === "all" || i.state === filter);
  const time = new Intl.DateTimeFormat(t.locale, { dateStyle: "medium", timeStyle: "short" });

  return (
    <main className="min-h-0 flex-1 overflow-y-auto p-3">
      <div className={`${panel} ${column} px-4 py-3`}>
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex items-center gap-2 text-sm">
          {t.history.filter}
          <select className={field} value={filter} onChange={(e) => setFilter(e.target.value as JobState | "all")}>
            <option value="all">{t.history.all}</option>
            {FILTERS.map((s) => (
              <option key={s} value={s}>
                {t.state[s]}
              </option>
            ))}
          </select>
        </label>
        <div className="ml-auto flex items-center gap-2 text-sm">
          {confirming ? (
            <>
              <span role="status">{t.history.confirm}</span>
              <button type="button" className={button} onClick={clear}>
                {t.remove}
              </button>
              <button type="button" className={button} autoFocus onClick={() => setConfirming(false)}>
                {t.cancel}
              </button>
            </>
          ) : (
            <button type="button" className={button} onClick={() => setConfirming(true)}>
              {t.history.clear}
            </button>
          )}
        </div>
      </div>
      {shown.length === 0 && <p className={`mt-4 ${muted}`}>{t.history.noMatch}</p>}
      <ul className="mt-2 divide-y divide-line">
        {shown.map((item) => (
          <li key={item.id} className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-0.5 py-2.5">
            <p className="truncate font-medium" title={item.name}>
              {item.name}
            </p>
            <time className={muted} dateTime={new Date(item.finishedAt).toISOString()}>
              {time.format(item.finishedAt)}
            </time>
            <p className="col-span-2 flex flex-wrap items-center gap-x-3 text-sm text-soft">
              <span
                className={`flex items-center gap-1 font-medium ${item.state === "failed" ? "text-danger" : item.state === "completed" ? "text-accent" : "text-ink"}`}
              >
                {item.state === "completed" && <Icon name="check" />}
                {item.state === "failed" && <Icon name="alert" />}
                {t.state[item.state]}
              </span>
              {item.error && (
                <>
                  <span>{t.errors[item.error]}</span>
                  <ErrorHelp code={item.error} />
                </>
              )}
              {item.outputName && (
                <>
                  <span className="min-w-0 truncate">
                    {item.outputName}
                    {item.outputBytes !== null && `, ${formatBytes(item.outputBytes, t.locale)}`}
                  </span>
                  {!android && (
                    <button
                      type="button"
                      className={link}
                      aria-label={t.revealLabel(item.outputName)}
                      onClick={() => run(revealHistory(item.id))}
                    >
                      {t.reveal}
                    </button>
                  )}
                </>
              )}
            </p>
          </li>
        ))}
      </ul>
      </div>
    </main>
  );
}
