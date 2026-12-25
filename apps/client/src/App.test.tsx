// @vitest-environment jsdom
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { mergeTargets } from "./jobs";
import type { Format, HistoryItem, Job, Preset, Route, Settings, Snapshot } from "./bindings";

const route = (input: Format, output: Format): Route => ({
  input, output, operation: "convert", engine: "native-image", lossy: false, note: "",
});

const job = (over: Partial<Job>): Job => ({
  id: 1, name: "a.png", state: "ready", target: null, progress: null, error: null, outputName: null, outputBytes: null, warnings: [],
  detection: { format: "png", bytes: 2000, extensionMatches: true },
  routes: [route("png", "jpeg"), route("png", "webp")],
  ...over,
});

const snap = (revision: number, jobs: Job[]): Snapshot => ({ revision, outputDir: null, jobs });

window.matchMedia = (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never;

function setup(initial: Snapshot, presets: Preset[] = [], history: HistoryItem[] = [], over: Partial<Settings> = {}, platform = "macos") {
  const calls = vi.fn();
  let media = { path: null as string | null, version: null as string | null, license: "GPL", found: "/opt/ffmpeg", error: null };
  let settings: Settings = { lang: "id", theme: "system", historyDays: 30, template: "sage", pattern: "dots", onboarded: true, surfaceOpacity: 50, ...over };
  mockIPC(
    (cmd, args) => {
      if (cmd === "snapshot") return initial;
      if (cmd === "app_info") return { version: "0", platform, routes: [route("png", "jpeg")], settings, storageError: null, backgroundImage: null };
      if (cmd === "presets") return presets;
      if (cmd === "history") return history;
      if (cmd === "media_status") return media;
      if (cmd === "use_found_media") media = { ...media, path: "/opt/ffmpeg", version: "9.1" };
      if (cmd === "save_settings") settings = (args as { settings: Settings }).settings;
      calls(cmd, args);
      if (cmd === "save_output") return true;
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
  const start = await screen.findByRole<HTMLButtonElement>("button", { name: "Konversi", current: false });
  expect(start.disabled).toBe(true);

  fireEvent.change(screen.getByLabelText("Format tujuan untuk a.png"), { target: { value: "jpeg" } });
  fireEvent.change(screen.getByLabelText("Format tujuan untuk b.csv"), { target: { value: "json" } });
  fireEvent.click(screen.getByRole("button", { name: "Konversi 2 file" }));
  expect(calls).toHaveBeenCalledWith("start_jobs", {
    requests: [{ id: 1, target: "jpeg", options: { quality: 85 } }, { id: 2, target: "json", options: { delimiter: "," } }],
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
  const start = screen.getByRole<HTMLButtonElement>("button", { name: "Konversi", current: false });
  fireEvent.click(start);
  await act(() => emit("snapshot", snap(2, [job({ state: "completed", target: "jpeg" })])));
  expect(start.disabled).toBe(true);

  fireEvent.change(screen.getByLabelText(/Kualitas JPEG/), { target: { value: "50" } });
  fireEvent.click(start);
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "jpeg", options: { quality: 50 } }] });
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
  expect((await screen.findByRole("alert")).textContent).toContain("file hasil sudah dihapus");
});

test("preset mengisi tujuan dan opsi, dan bisa disimpan", async () => {
  const preset: Preset = { id: 7, name: "Web", target: "jpeg", options: { quality: 70, width: 1600 } };
  const calls = setup(snap(1, [job({}), job({ id: 2, name: "x.csv", routes: [route("csv", "json")] })]), [preset]);
  fireEvent.change(await screen.findByLabelText("Pakai preset"), { target: { value: "7" } });
  fireEvent.click(screen.getByRole("button", { name: "Konversi", current: false }));
  const options = { quality: 70, width: 1600 };
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "jpeg", options }] });

  fireEvent.click(screen.getByRole("button", { name: "Simpan preset" }));
  fireEvent.change(screen.getByLabelText("Nama preset"), { target: { value: "Blog" } });
  fireEvent.click(screen.getByRole("button", { name: "Simpan" }));
  expect(calls).toHaveBeenLastCalledWith("save_preset", { name: "Blog", target: "jpeg", options });
});

test("menggabungkan file tidak menyertakan arsip gabungan", async () => {
  const packed = job({ id: 3, name: "arsip.zip", detection: null, routes: [], target: "zip", state: "completed" });
  const calls = setup(snap(1, [job({}), job({ id: 2, name: "b.png" }), packed]));
  fireEvent.click(await screen.findByRole("button", { name: "Gabungkan jadi" }));
  expect(calls).toHaveBeenLastCalledWith("pack_jobs", { ids: [1, 2], target: "zip" });
});

test("riwayat bisa disaring dan dihapus setelah konfirmasi", async () => {
  const item = (id: number, over: Partial<HistoryItem>): HistoryItem => ({
    id, finishedAt: 0, name: `${id}.png`, from: "png", to: "jpeg", state: "completed", error: null,
    outputName: `${id}.jpg`, outputBytes: 1500, ...over,
  });
  const bad = item(2, { state: "failed", error: "CORRUPT_INPUT", outputName: null, outputBytes: null });
  const calls = setup(snap(1, []), [], [item(1, {}), bad]);
  fireEvent.click(await screen.findByRole("button", { name: "Riwayat" }));
  expect(await screen.findByText("file rusak")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Status"), { target: { value: "failed" } });
  expect(screen.queryByText("1.png")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Hapus riwayat" }));
  expect(calls).not.toHaveBeenCalledWith("clear_history", expect.anything());
  fireEvent.click(screen.getByRole("button", { name: "Hapus" }));
  expect(await screen.findByText("Belum ada riwayat.")).toBeTruthy();
});

test("bahasa berganti tanpa kehilangan pilihan tujuan", async () => {
  setup(snap(1, [job({})]));
  fireEvent.change(await screen.findByLabelText("Format tujuan untuk a.png"), { target: { value: "webp" } });
  fireEvent.click(await screen.findByRole("button", { name: "Pengaturan" }));
  fireEvent.change(await screen.findByLabelText("Bahasa"), { target: { value: "en" } });
  fireEvent.click(await screen.findByRole("button", { name: "Convert", current: false }));
  const target = await screen.findByLabelText<HTMLSelectElement>("Target format for a.png");
  expect(target.value).toBe("webp");
  expect(document.documentElement.lang).toBe("en");
});

test("video menampilkan opsinya sendiri dan progres saat berjalan", async () => {
  const video = job({ name: "v.mov", detection: { format: "mov", bytes: 9, extensionMatches: true }, routes: [route("mov", "mp4"), route("mov", "mp3")] });
  const calls = setup(snap(1, [video]));
  const target = await screen.findByLabelText("Format tujuan untuk v.mov");
  const start = () => fireEvent.click(screen.getByRole("button", { name: "Konversi", current: false }));
  fireEvent.change(target, { target: { value: "mp4" } });
  start();
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "mp4", options: {} }] });
  fireEvent.change(screen.getByLabelText("Kualitas video"), { target: { value: "small" } });
  start();
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "mp4", options: { videoQuality: "small" } }] });
  fireEvent.change(target, { target: { value: "mp3" } });
  fireEvent.change(screen.getByLabelText("Bitrate"), { target: { value: "128" } });
  start();
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "mp3", options: { audioKbps: 128 } }] });

  await act(() => emit("snapshot", snap(2, [{ ...video, state: "running", target: "mp3", progress: 42 }])));
  expect(screen.getByRole<HTMLProgressElement>("progressbar", { name: "Progres v.mov" }).value).toBe(42);
});

test("FFmpeg baru dipakai setelah dipilih di Pengaturan", async () => {
  const calls = setup(snap(1, []));
  fireEvent.click(await screen.findByRole("button", { name: "Pengaturan" }));
  const use = await screen.findByRole("button", { name: "Pakai /opt/ffmpeg" });
  expect(calls).not.toHaveBeenCalledWith("use_found_media", expect.anything());
  fireEvent.click(use);
  expect(await screen.findByText(/FFmpeg 9.1 \(GPL\)/)).toBeTruthy();
});

test("panduan awal tampil sekali, lalu bisa ditutup", async () => {
  const calls = setup(snap(1, []), [], [], { onboarded: false });
  fireEvent.click(await screen.findByRole("button", { name: "Mulai pakai" }));
  expect(await screen.findByRole("button", { name: "Pengaturan" })).toBeTruthy();
  expect(calls).toHaveBeenCalledWith("save_settings", { settings: expect.objectContaining({ onboarded: true }) });
});

test("error FFmpeg punya alasan dan link ke pengaturan", async () => {
  const error = { code: "ENGINE_MISSING" as const, message: "butuh FFmpeg" };
  setup(snap(1, [job({ state: "unsupported", routes: [], error })]));
  fireEvent.click(await screen.findByRole("button", { name: "Kenapa gagal?" }));
  expect(screen.getByText(/punya encoder/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Buka pengaturan FFmpeg" }));
  expect(await screen.findByRole("heading", { name: "Audio dan video" })).toBeTruthy();
});

test("di Android hasil disimpan lewat tombol, tanpa folder atau FFmpeg", async () => {
  const done = job({ state: "completed", target: "jpeg", outputName: "a.jpg", outputBytes: 10 });
  const calls = setup(snap(1, [done]), [], [], { onboarded: false }, "android");
  fireEvent.click(await screen.findByRole("button", { name: "Simpan a.jpg" }));
  expect(calls).toHaveBeenCalledWith("save_output", { id: 1 });
  await screen.findByText("Tersimpan");
  expect(screen.queryByRole("button", { name: "Tambah folder" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Ganti" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Pengaturan" }));
  expect(screen.queryByRole("button", { name: "Pakai gambar sendiri" })).toBeNull();
  expect(screen.queryByText("Audio dan video")).toBeNull();
});

test("di Android error audio tidak menyuruh memasang FFmpeg", async () => {
  const lagu = job({
    state: "unsupported",
    routes: [],
    error: { code: "ENGINE_MISSING", message: "aktifkan FFmpeg di Pengaturan" },
  });
  setup(snap(1, [lagu]), [], [], {}, "android");
  await screen.findByText("Audio dan video belum bisa dikonversi di Android.");
  expect(screen.queryByText("aktifkan FFmpeg di Pengaturan")).toBeNull();
  expect(screen.queryByRole("button", { name: "Buka pengaturan FFmpeg" })).toBeNull();
});

const pdf = job({
  name: "a.pdf",
  detection: { format: "pdf", bytes: 2000, extensionMatches: true },
  routes: [route("pdf", "png"), route("pdf", "txt")],
});

test("PDF ke gambar menawarkan DPI, bukan lebar dan tinggi", async () => {
  const calls = setup(snap(1, [pdf]));
  fireEvent.change(await screen.findByLabelText(/tujuan.*a\.pdf/i), { target: { value: "png" } });
  expect(screen.queryByLabelText("Lebar maks.")).toBeNull();
  fireEvent.change(screen.getByLabelText("Ketajaman"), { target: { value: "300" } });
  fireEvent.click(screen.getByRole("button", { name: "Konversi", current: false }));
  expect(calls).toHaveBeenLastCalledWith("start_jobs", { requests: [{ id: 1, target: "png", options: { dpi: 300 } }] });
});

test("gabungan PDF hanya ditawarkan kalau isinya gambar", () => {
  const targets: Format[] = ["zip", "pdf"];
  expect(mergeTargets([job({}), job({ id: 2 })], targets)).toEqual(["zip", "pdf"]);
  expect(mergeTargets([job({}), pdf], targets)).toEqual(["zip"]);

  const heic = { format: "heic" as const, bytes: 2000, extensionMatches: true };
  expect(mergeTargets([job({}), job({ id: 2, detection: heic, routes: [route("heic", "pdf")] })], targets)).toContain("pdf");
  expect(mergeTargets([job({}), job({ id: 2, detection: heic, routes: [] })], targets)).toEqual(["zip"]);
});

test("preset tidak ditawarkan kalau halaman PDF dan gambar punya opsi berbeda", async () => {
  const image = job({ id: 2, name: "b.jpg", routes: [route("jpeg", "png")] });
  setup(snap(1, [pdf, image]));
  fireEvent.change(await screen.findByLabelText(/tujuan.*a\.pdf/i), { target: { value: "png" } });
  expect(screen.getByRole("button", { name: "Simpan preset" })).toBeTruthy();
  fireEvent.change(screen.getByLabelText(/tujuan.*b\.jpg/i), { target: { value: "png" } });
  expect(screen.queryByRole("button", { name: "Simpan preset" })).toBeNull();
});
