//! Menjaga tipe TypeScript tetap sama dengan tipe Rust.
//! Perbarui dengan `pnpm bindings`.

use ts_rs::{Config, TS};

use crate::*;

#[test]
fn typescript_bindings_are_current() {
    let cfg = Config::default();
    let mut text = String::from("// Dibuat otomatis oleh `pnpm bindings`. Jangan diedit.\n");
    for decl in [
        Format::decl(&cfg),
        ErrorCode::decl(&cfg),
        ConvertError::decl(&cfg),
        Detection::decl(&cfg),
        Engine::decl(&cfg),
        Operation::decl(&cfg),
        Route::decl(&cfg),
        JobState::decl(&cfg),
        Job::decl(&cfg),
        VideoQuality::decl(&cfg),
        Options::decl(&cfg),
        Lang::decl(&cfg),
        Theme::decl(&cfg),
        Background::decl(&cfg),
        Accent::decl(&cfg),
        Settings::decl(&cfg),
        Preset::decl(&cfg),
        HistoryItem::decl(&cfg),
        Snapshot::decl(&cfg),
    ] {
        text.push_str(&format!("\nexport {decl}\n"));
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/client/src/bindings.ts"
    );
    if std::env::var_os("UPDATE_BINDINGS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let current = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        current == text,
        "bindings.ts usang; jalankan `pnpm bindings`"
    );
}
