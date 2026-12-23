import { useT } from "./i18n";
import { Icon, Logo } from "./icons";
import type { AppInfo } from "./ipc";
import { MediaSettings } from "./MediaSettings";
import { heading, muted, panel, primary } from "./ui";
import type { Run } from "./useQueue";

/** Panduan sekali di awal: apa yang sudah siap, dan apa yang perlu dipasang sendiri. */
export function Welcome({ info, run, onDone }: { info: AppInfo; run: Run; onDone: () => void }) {
  const t = useT();
  const ready = (title: string, text: string, ok: boolean) => (
    <section className={`${panel} flex items-start gap-3 p-4`}>
      <span className={`grid size-8 shrink-0 place-items-center rounded-full bg-wash ${ok ? "text-accent" : "text-danger"}`}>
        <Icon name={ok ? "check" : "alert"} />
      </span>
      <div>
        <h3 className={heading}>{title}</h3>
        <p className={muted}>{text}</p>
      </div>
    </section>
  );

  return (
    <main className="min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex max-w-5xl flex-col gap-3 p-4">
        <div className={`${panel} flex items-center gap-4 p-5`}>
          <Logo className="size-14" />
          <div>
            <h2 className="text-2xl font-semibold tracking-tight">{t.welcome.title}</h2>
            <p className={`mt-1 ${muted}`}>{t.welcome.intro}</p>
          </div>
        </div>
        {ready(t.welcome.basic, t.welcome.basicReady, true)}
        {ready(
          t.welcome.storage,
          info.storageError ? `${t.settings.storage} ${info.storageError}` : t.welcome.storageReady,
          !info.storageError,
        )}
        <div className={`${panel} space-y-3 p-5`}>
          <p>{t.welcome.mediaOptional}</p>
          <MediaSettings run={run} platform={info.platform} />
        </div>
        <button type="button" className={`${primary} self-end`} onClick={onDone}>
          {t.welcome.start}
        </button>
      </div>
    </main>
  );
}
