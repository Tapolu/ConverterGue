import { invoke } from "@tauri-apps/api/core";

// Cermin dari `Route` di crates/core/src/registry.rs.
export interface Route {
  input: string;
  output: string;
  operation: "convert";
  engine: "native-image" | "native-data";
  lossy: boolean;
  note: string;
}

export interface AppInfo {
  version: string;
  routes: Route[];
}

export const getAppInfo = () => invoke<AppInfo>("app_info");
