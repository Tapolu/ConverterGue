import { useCallback, useEffect, useState } from "react";
import { useT } from "./i18n";
import { type MediaStatus, enableFoundMedia, getMediaStatus, pickMedia, removeMedia } from "./ipc";
import { button, muted } from "./ui";
import type { Run } from "./useQueue";

/** FFmpeg hanya dijalankan setelah pengguna memilihnya di sini. */
export function MediaSettings({ run }: { run: Run }) {
  const t = useT();
  const [status, setStatus] = useState<MediaStatus>();
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => getMediaStatus().then(setStatus), []);
  useEffect(() => run(load()), [run, load]);

  const act = (action: () => Promise<void>) => {
    setBusy(true);
    run(
      action()
        .then(load)
        .finally(() => setBusy(false)),
    );
  };

  if (!status) return null;
  return (
    <section>
      <h2 className="font-medium">{t.media.title}</h2>
      <p className={`mt-1 max-w-prose ${muted}`}>{t.media.help}</p>
      {status.path && (
        <p className="mt-2 text-sm break-all">
          {status.version && `FFmpeg ${status.version} (${status.license}), `}
          {status.path}
        </p>
      )}
      {status.error && (
        <p role="alert" className="mt-1 text-sm text-red-700 dark:text-red-400">
          {status.error}
        </p>
      )}
      {!status.path && !status.found && <p className="mt-2 text-sm">{t.media.notFound}</p>}
      <div className="mt-2 flex flex-wrap items-center gap-2">
        {!status.path && status.found && (
          <button type="button" className={button} disabled={busy} onClick={() => act(enableFoundMedia)}>
            {t.media.use(status.found)}
          </button>
        )}
        <button type="button" className={button} disabled={busy} onClick={() => act(pickMedia)}>
          {t.media.pick}
        </button>
        {status.path && (
          <button type="button" className={button} disabled={busy} onClick={() => act(removeMedia)}>
            {t.media.stop}
          </button>
        )}
      </div>
    </section>
  );
}
