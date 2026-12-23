import { createContext, useContext, useState } from "react";
import type { ErrorCode } from "./bindings";
import { useT } from "./i18n";
import { link } from "./ui";

/** Membuka bagian FFmpeg di Pengaturan. */
export const OpenMedia = createContext<() => void>(() => {});

/** Alasan dan saran untuk satu kode error, plus jalan pintas kalau bisa diperbaiki di Pengaturan. */
export function ErrorHelp({ code }: { code: ErrorCode }) {
  const t = useT();
  const openMedia = useContext(OpenMedia);
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className={link} aria-expanded={open} onClick={() => setOpen(!open)}>
        {t.help.why}
      </button>
      {code === "ENGINE_MISSING" && (
        <button type="button" className={link} onClick={openMedia}>
          {t.help.openMedia}
        </button>
      )}
      {open && <span className="basis-full text-ink">{t.help.codes[code]}</span>}
    </>
  );
}
