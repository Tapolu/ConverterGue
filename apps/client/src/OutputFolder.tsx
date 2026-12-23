import { useT } from "./i18n";
import { pickOutputDir, resetOutputDir } from "./ipc";
import { button } from "./ui";
import type { Run } from "./useQueue";

export function OutputFolder({ dir, run }: { dir: string | null; run: Run }) {
  const t = useT();
  return (
    <div className="flex min-w-0 items-center gap-2 text-sm">
      <span className="max-w-64 truncate" title={dir ?? undefined}>
        {t.saveTo} {dir ?? t.sourceFolder}
      </span>
      <button type="button" className={button} onClick={() => run(pickOutputDir())}>
        {t.change}
      </button>
      {dir && (
        <button type="button" className={button} onClick={() => run(resetOutputDir())}>
          {t.useSource}
        </button>
      )}
    </div>
  );
}
