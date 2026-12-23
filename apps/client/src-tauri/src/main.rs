#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use convertergue_core::{Route, routes};
use serde::Serialize;

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    routes: &'static [Route],
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        routes: routes(),
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("aplikasi gagal dijalankan");
}
