import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "./i18n";
import { type MediaStatus, enableFoundMedia, getMediaStatus, openFfmpegSite, pickMedia, removeMedia } from "./ipc";
import { button, heading, link, muted } from "./ui";
import type { Run } from "./useQueue";

const INSTALL = {
  macos: "brew install ffmpeg",
  windows: "winget install Gyan.FFmpeg",
  linux: "sudo apt install ffmpeg",
};

interface Props {
  run: Run;
  platform: string;
  /** Digulir ke layar, saat dibuka dari link pada error. */
  focus?: boolean;
  className?: string;
}

/** FFmpeg hanya dijalankan setelah pengguna memilihnya di sini. */
export function MediaSettings({ run, platform, focus, className }: Props) {
  const t = useT();
  const [status, setStatus] = useState<MediaStatus>();
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const section = useRef<HTMLElement>(null);
  const os = platform === "macos" || platform === "windows" ? platform : "linux";

  const load = useCallback(() => getMediaStatus().then(setStatus), []);
  useEffect(() => run(load()), [run, load]);
  const loaded = status !== undefined;
  useEffect(() => {
    if (focus && loaded) section.current?.scrollIntoView?.();
  }, [focus, loaded]);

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
    <section ref={section} className={className}>
      <h2 className={heading}>{t.media.title}</h2>
      <p className={`mt-1 max-w-prose ${muted}`}>{t.media.help}</p>
      {status.path && (
        <p className="mt-2 text-sm break-all">
          {status.version && `FFmpeg ${status.version} (${status.license}), `}
          {status.path}
        </p>
      )}
      {status.error && (
        <p role="alert" className="mt-1 text-sm text-danger">
          {status.error}
        </p>
      )}
      {!status.path && !status.found && (
        <div className="mt-3 space-y-2">
          <p>{t.media.notFound}</p>
          <h3 className="font-semibold">{t.guide.title}</h3>
          <p>{t.guide.steps[os]}</p>
          <p className="flex flex-wrap items-center gap-2">
            <code className="rounded-md bg-wash px-2.5 py-1.5 font-mono select-all">{INSTALL[os]}</code>
            <button
              type="button"
              className={button}
              onClick={() => run(navigator.clipboard.writeText(INSTALL[os]).then(() => setCopied(true)))}
            >
              {copied ? t.guide.copied : t.guide.copy}
            </button>
          </p>
          <p className={muted}>{t.guide.after}</p>
        </div>
      )}
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {!status.path && status.found && (
          <button type="button" className={button} disabled={busy} onClick={() => act(enableFoundMedia)}>
            {t.media.use(status.found)}
          </button>
        )}
        <button type="button" className={button} disabled={busy} onClick={() => act(pickMedia)}>
          {t.media.pick}
        </button>
        {!status.path && (
          <button type="button" className={button} disabled={busy} onClick={() => act(async () => {})}>
            {t.guide.recheck}
          </button>
        )}
        {status.path && (
          <button type="button" className={button} disabled={busy} onClick={() => act(removeMedia)}>
            {t.media.stop}
          </button>
        )}
        {!status.path && (
          <button type="button" className={link} onClick={() => run(openFfmpegSite())}>
            {t.guide.site}
          </button>
        )}
      </div>
    </section>
  );
}
