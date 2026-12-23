use convertergue_core::{ErrorCode, Format, Lang, Options, Settings, Store, Theme};
use tempfile::TempDir;

#[test]
fn presets_and_settings_survive_reopening() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("baru/data.db");
    let store = Store::open(&path).unwrap();
    assert_eq!(store.settings().unwrap(), Settings::default());
    let settings = Settings {
        lang: Lang::En,
        theme: Theme::Dark,
        history_days: 7,
        ..Settings::default()
    };
    store.set_settings(&settings).unwrap();
    let web = |quality| Options {
        quality: Some(quality),
        width: Some(1600),
        ..Options::default()
    };
    store.save_preset(" Web ", Format::Jpeg, &web(80)).unwrap();
    store.save_preset("Web", Format::Jpeg, &web(70)).unwrap();
    for (name, target, options) in [
        ("", Format::Jpeg, web(80)),
        ("x", Format::Png, web(80)),
        ("x", Format::Jpeg, web(0)),
        ("x", Format::Html, web(80)),
    ] {
        let error = store.save_preset(name, target, &options).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidOptions);
    }
    drop(store);

    let store = Store::open(&path).unwrap();
    assert_eq!(store.settings().unwrap(), settings);
    let presets = store.presets().unwrap();
    assert_eq!(presets.len(), 1);
    assert_eq!(store.preset("Web").unwrap().options, web(70));
    store.delete_preset(presets[0].id).unwrap();
    assert_eq!(store.preset("Web").unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn newer_or_damaged_databases_are_left_alone() {
    let dir = TempDir::new().unwrap();
    let newer = dir.path().join("baru.db");
    drop(Store::open(&newer).unwrap());
    let mut bytes = std::fs::read(&newer).unwrap();
    bytes[63] = 99; // user_version di header SQLite
    std::fs::write(&newer, &bytes).unwrap();
    assert!(Store::open(&newer).is_err());
    assert_eq!(std::fs::read(&newer).unwrap(), bytes);

    let damaged = dir.path().join("rusak.db");
    std::fs::write(&damaged, "bukan database ".repeat(100)).unwrap();
    assert!(Store::open(&damaged).is_err());
}
