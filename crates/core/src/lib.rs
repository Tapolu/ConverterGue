//! Inti ConverterGue. CLI dan app desktop memakai crate ini, tanpa logika konversi sendiri.

mod cancel;
mod convert;
mod data;
mod error;
mod format;
mod picture;
mod queue;
mod registry;

pub use cancel::CancelToken;
pub use convert::{Outcome, Request, convert};
pub use error::{ConvertError, ErrorCode};
pub use format::{Detection, Format, detect};
pub use queue::{Job, JobState, Queue, Snapshot};
pub use registry::{Engine, Operation, Options, Route, find_route, routes};

#[cfg(test)]
mod bindings;
