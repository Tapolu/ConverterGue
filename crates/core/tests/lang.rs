//! Terpisah dari tes lain karena bahasa berlaku untuk seluruh proses.

use convertergue_core::{Format, Lang, find_route, set_lang};

#[test]
fn messages_follow_the_language() {
    let note = || serde_json::to_string(find_route(Format::Md, Format::Txt).unwrap()).unwrap();
    let error = || find_route(Format::Png, Format::Csv).unwrap_err().message;
    assert!(note().contains("hilang") && error().contains("tidak didukung"));
    set_lang(Lang::En);
    assert!(note().contains("is lost") && error().contains("not supported"));
}
