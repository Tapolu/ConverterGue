// @vitest-environment jsdom
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "./App";
import type { Format, Job, Route, Snapshot } from "./bindings";

const route = (input: Format, output: Format): Route => ({
  input, output, operation: "convert", engine: "native-image", lossy: false, note: "",
});

const job = (over: Partial<Job>): Job => ({
  id: 1, name: "a.png", state: "ready", target: null, error: null, outputName: null, outputBytes: null, warnings: [],
  detection: { format: "png", bytes: 2000, extensionMatches: true },
  routes: [route("png", "jpeg"), route("png", "webp")],
  ...over,
});

const snap = (revision: number, jobs: Job[]): Snapshot => ({ revision, outputDir: null, jobs });

function setup(initial: Snapshot) {
  const calls = vi.fn();
  mockIPC(
    (cmd, args) => {
      if (cmd === "snapshot") return initial;
      if (cmd === "app_info") return { version: "0", routes: [route("png", "jpeg")] };
      calls(cmd, args);
      if (cmd === "reveal_output") throw { code: "NOT_FOUND", message: "file hasil sudah dihapus" };
    },
    { shouldMockEvents: true },
  );
  render(<App />);
  return calls;
}

afterEach(async () => {
  cleanup();
  // Listener dilepas secara async; mock harus masih ada saat itu terjadi.
  await new Promise((done) => setTimeout(done));
  clearMocks();
});

test("memilih tujuan lalu mengirim opsi yang relevan saja", async () => {
  const csv = job({ id: 2, name: "b.csv", detection: { format: "csv", bytes: 1, extensionMatches: true }, routes: [route("csv", "json")] });
  const calls = setup(snap(1, [job({}), csv]));
  const start = await screen.findByRole<HTMLButtonElement>("button", { name: "Konversi" });
  expect(start.disabled).toBe(true);

  fireEvent.change(screen.getByLabelText("Format tujuan untuk a.png"), { target: { value: "jpeg" } });
  fireEvent.change(screen.getByLabelText("Format tujuan untuk b.csv"), { target: { value: "json" } });
  fireEvent.click(screen.getByRole("button", { name: "Konversi 2 file" }));
  expect(calls).toHaveBeenCalledWith("start_jobs", {
    requests: [{ id: 1, target: "jpeg", quality: 85 }, { id: 2, target: "json", delimiter: "," }],
  });
});

test("status ikut event terbaru dan mengabaikan yang lama", async () => {
  const calls = setup(snap(1, [job({})]));
  await screen.findByText("a.png");
  await act(() => emit("snapshot", snap(5, [job({ state: "running", target: "jpeg" })])));
  await act(() => emit("snapshot", snap(3, [job({})])));
  expect(screen.getByText("Memproses…")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Batalkan a.png" }));
  expect(calls).toHaveBeenCalledWith("cancel_jobs", { ids: [1] });
});

test("file selesai hanya bisa diulang kalau pengaturannya berubah", async () => {
  const calls = setup(snap(1, [job({})]));
  fireEvent.change(await screen.findByLabelText("Format tujuan untuk a.png"), { target: { value: "jpeg" } });
  const start = screen.getByRole<HTMLButtonElement>("button", { name: "Konversi" });
  fireEvent.click(start);
  await act(() => emit("snapshot", snap(2, [job({ state: "completed", target: "jpeg" })])));
  expect(start.disabled).toBe(true);

  fireEvent.change(screen.getByLabelText(/Kualitas JPEG/), { target: { value: "50" } });
  fireEvent.click(start);
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "jpeg", quality: 50 }] });
});

test("hasil, kegagalan, dan error aksi ditampilkan", async () => {
  setup(
    snap(1, [
      job({ state: "completed", target: "jpeg", outputName: "a.jpg", outputBytes: 1500 }),
      job({ id: 2, name: "x.bin", state: "unsupported", detection: null, routes: [], error: { code: "UNSUPPORTED_FORMAT", message: "format file tidak dikenali" } }),
    ]),
  );
  expect(await screen.findByText("a.jpg, 1,5 KB")).toBeTruthy();
  expect(screen.getByText("format file tidak dikenali")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Buka lokasi a.jpg" }));
  expect((await screen.findByRole("alert")).textContent).toBe("file hasil sudah dihapus");
});
