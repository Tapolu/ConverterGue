import { useCallback, useEffect, useState } from "react";
import type { ConvertError, ErrorCode, Preset, Snapshot } from "./bindings";
import { type AppInfo, errorMessage, getAppInfo, getPresets, getSnapshot, onDragging, onSnapshot } from "./ipc";

const errorOf = (e: unknown) => ({
  message: errorMessage(e),
  code: typeof e === "object" && e !== null && "code" in e ? (e as ConvertError).code : undefined,
});

/** Objek pekerjaan yang isinya sama dipakai lagi, supaya barisnya tidak digambar ulang. */
function keepUnchanged(now: Snapshot | undefined, next: Snapshot): Snapshot {
  const old = new Map(now?.jobs.map((job) => [job.id, job]));
  const jobs = next.jobs.map((job) => {
    const before = old.get(job.id);
    return before && JSON.stringify(before) === JSON.stringify(job) ? before : job;
  });
  return { ...next, jobs };
}

/** Data dari Rust. UI tidak menyimpan salinan status sendiri. */
export function useQueue() {
  const [info, setInfo] = useState<AppInfo>();
  const [presets, setPresets] = useState<Preset[]>([]);
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [dragging, setDragging] = useState(false);
  const [error, setError] = useState<{ message: string; code?: ErrorCode | undefined }>();

  /** Membaca ulang pengaturan dan preset. */
  const reload = useCallback(async () => {
    const [nextInfo, nextPresets] = await Promise.all([getAppInfo(), getPresets()]);
    setInfo(nextInfo);
    setPresets(nextPresets);
  }, []);

  useEffect(() => {
    let live = true;
    const fail = (e: unknown) => live && setError(errorOf(e));
    const apply = (next: Snapshot) =>
      live && setSnapshot((now) => (now && now.revision > next.revision ? now : keepUnchanged(now, next)));

    const listeners = [onSnapshot(apply), onDragging((d) => live && setDragging(d))];
    // Ambil keadaan awal setelah listener siap, supaya tidak ada perubahan yang terlewat.
    Promise.all(listeners).then(getSnapshot).then(apply).catch(fail);
    reload().catch(fail);

    return () => {
      live = false;
      for (const l of listeners) l.then((stop) => stop(), () => {});
    };
  }, [reload]);

  /** Menjalankan aksi dan menampilkan error-nya kalau gagal. */
  const run = useCallback((action: Promise<unknown>) => {
    setError(undefined);
    action.catch((e: unknown) => setError(errorOf(e)));
  }, []);

  return { info, presets, snapshot, dragging, error, run, reload };
}

export type Run = ReturnType<typeof useQueue>["run"];
