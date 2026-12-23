import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ConvertError, Format, Route, Snapshot } from "./bindings";

export interface AppInfo {
  version: string;
  routes: Route[];
}

export interface StartRequest {
  id: number;
  target: Format;
  quality?: number;
  delimiter?: string;
}

export const getAppInfo = () => invoke<AppInfo>("app_info");
export const getSnapshot = () => invoke<Snapshot>("snapshot");
export const pickFiles = () => invoke<void>("pick_files");
export const pickOutputDir = () => invoke<void>("pick_output_dir");
export const resetOutputDir = () => invoke<void>("reset_output_dir");
export const startJobs = (requests: StartRequest[]) => invoke<void>("start_jobs", { requests });
export const cancelJobs = (ids: number[]) => invoke<void>("cancel_jobs", { ids });
export const removeJobs = (ids: number[]) => invoke<void>("remove_jobs", { ids });
export const revealOutput = (id: number) => invoke<void>("reveal_output", { id });

export const onSnapshot = (handle: (s: Snapshot) => void) =>
  listen<Snapshot>("snapshot", (e) => handle(e.payload));
export const onDragging = (handle: (active: boolean) => void) =>
  listen<boolean>("dragging", (e) => handle(e.payload));

export const errorMessage = (e: unknown) =>
  typeof e === "object" && e !== null && "message" in e ? (e as ConvertError).message : String(e);
