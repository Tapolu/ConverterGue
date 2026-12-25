//! Inti ConverterGue. CLI dan app desktop memakai crate ini, tanpa logika konversi sendiri.

mod archive;
mod cancel;
mod convert;
mod data;
mod error;
mod format;
mod heic;
mod lang;
mod media;
mod pdf;
mod picture;
mod queue;
mod registry;
mod store;
mod text;
mod worker;

pub use cancel::CancelToken;
pub use convert::{Outcome, PackRequest, Request, convert, pack};
pub use error::{ConvertError, ErrorCode};
pub use format::{Detection, Format, detect};
pub use lang::{Lang, Text, lang, set_lang};
pub use media::{MediaEngine, VideoQuality};
pub use queue::{Job, JobState, Queue, Snapshot};
pub use registry::{Engine, Operation, Options, Route, find_route, routes};
pub use store::{HistoryItem, Pattern, Preset, Settings, Store, Template, Theme};
pub use worker::enable_pdf_worker;

#[cfg(test)]
mod bindings;
