import { useCallback, useEffect, useState } from "react";
import type { Snapshot } from "./bindings";
import { type AppInfo, errorMessage, getAppInfo, getSnapshot, onDragging, onSnapshot } from "./ipc";

/** Status antrean dari Rust. UI tidak menyimpan salinan status sendiri. */
export function useQueue() {
  const [info, setInfo] = useState<AppInfo>();
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [dragging, setDragging] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    let live = true;
    const fail = (e: unknown) => live && setError(errorMessage(e));
    const apply = (next: Snapshot) =>
      live && setSnapshot((now) => (now && now.revision > next.revision ? now : next));

    const listeners = [onSnapshot(apply), onDragging((d) => live && setDragging(d))];
    // Ambil keadaan awal setelah listener siap, supaya tidak ada perubahan yang terlewat.
    Promise.all(listeners).then(getSnapshot).then(apply).catch(fail);
    getAppInfo().then((i) => live && setInfo(i), fail);

    return () => {
      live = false;
      for (const l of listeners) l.then((stop) => stop(), () => {});
    };
  }, []);

  /** Menjalankan aksi dan menampilkan error-nya kalau gagal. */
  const run = useCallback((action: Promise<unknown>) => {
    setError(undefined);
    action.catch((e: unknown) => setError(errorMessage(e)));
  }, []);

  return { info, snapshot, dragging, error, run };
}
