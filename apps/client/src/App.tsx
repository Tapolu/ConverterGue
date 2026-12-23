import { useEffect, useState } from "react";
import { type AppInfo, getAppInfo } from "./ipc";

export function App() {
  const [info, setInfo] = useState<AppInfo>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    getAppInfo().then(setInfo, (e: unknown) => setError(String(e)));
  }, []);

  return (
    <main className="min-h-screen bg-white px-8 py-6 text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
      <header className="mb-6 flex items-baseline justify-between">
        <h1 className="text-xl font-semibold">ConverterGue</h1>
        {info && <span className="text-sm text-neutral-600 dark:text-neutral-400">v{info.version}</span>}
      </header>
      {error && <p role="alert">Gagal memuat mesin konversi: {error}</p>}
      {!info && !error && <p role="status">Memuat…</p>}
      {info && (
        <>
          <p className="mb-4 max-w-prose">
            Konversi lewat jendela ini belum tersedia. Untuk sekarang pakai CLI; daftar di bawah dibaca dari
            mesin yang sama.
          </p>
          <table className="w-full text-left text-sm">
            <caption className="sr-only">Konversi yang didukung</caption>
            <thead className="border-b border-neutral-300 dark:border-neutral-700">
              <tr>
                <th scope="col" className="py-2 pr-4 font-medium">Dari</th>
                <th scope="col" className="py-2 pr-4 font-medium">Ke</th>
                <th scope="col" className="py-2 font-medium">Catatan</th>
              </tr>
            </thead>
            <tbody>
              {info.routes.map((r) => (
                <tr key={`${r.input}-${r.output}`} className="border-b border-neutral-200 dark:border-neutral-800">
                  <td className="py-2 pr-4 uppercase">{r.input}</td>
                  <td className="py-2 pr-4 uppercase">{r.output}</td>
                  <td className="py-2">{r.note}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </main>
  );
}
