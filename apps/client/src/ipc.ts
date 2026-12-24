import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ConvertError, Format, HistoryItem, Options, Preset, Route, Settings, Snapshot } from "./bindings";

export interface AppInfo {
  version: string;
  platform: string;
  routes: Route[];
  settings: Settings;
  storageError: string | null;
  backgroundImage: string | null;
}

export interface MediaStatus {
  path: string | null;
  version: string | null;
  license: string | null;
  found: string | null;
  error: string | null;
}

export interface StartRequest {
  id: number;
  target: Format;
  options: Options;
}

export const getAppInfo = () => invoke<AppInfo>("app_info");
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const pickBackground = () => invoke<void>("pick_background");
export const removeBackground = () => invoke<void>("remove_background");
export const getPresets = () => invoke<Preset[]>("presets");
export const savePreset = (name: string, target: Format, options: Options) =>
  invoke<void>("save_preset", { name, target, options });
export const deletePreset = (id: number) => invoke<void>("delete_preset", { id });
export const getHistory = () => invoke<HistoryItem[]>("history");
export const clearHistory = () => invoke<void>("clear_history");
export const revealHistory = (id: number) => invoke<void>("reveal_history", { id });

export const getMediaStatus = () => invoke<MediaStatus>("media_status");
export const enableFoundMedia = () => invoke<void>("use_found_media");
export const pickMedia = () => invoke<void>("pick_media");
export const openFfmpegSite = () => invoke<void>("open_ffmpeg_site");
export const removeMedia = () => invoke<void>("remove_media");

export const getSnapshot = () => invoke<Snapshot>("snapshot");
export const pickFiles = (folders = false) => invoke<void>("pick_files", { folders });
export const pickOutputDir = () => invoke<void>("pick_output_dir");
export const resetOutputDir = () => invoke<void>("reset_output_dir");
export const startJobs = (requests: StartRequest[]) => invoke<void>("start_jobs", { requests });
export const packJobs = (ids: number[], target: Format) => invoke<void>("pack_jobs", { ids, target });
export const cancelJobs = (ids: number[]) => invoke<void>("cancel_jobs", { ids });
export const removeJobs = (ids: number[]) => invoke<void>("remove_jobs", { ids });
export const saveOutput = (id: number) => invoke<boolean>("save_output", { id });
export const revealOutput = (id: number) => invoke<void>("reveal_output", { id });

export const onSnapshot = (handle: (s: Snapshot) => void) =>
  listen<Snapshot>("snapshot", (e) => handle(e.payload));
export const onDragging = (handle: (active: boolean) => void) =>
  listen<boolean>("dragging", (e) => handle(e.payload));

export const errorMessage = (e: unknown) =>
  typeof e === "object" && e !== null && "message" in e ? (e as ConvertError).message : String(e);
