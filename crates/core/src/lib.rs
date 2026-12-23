//! Inti ConverterGue. CLI dan app desktop memakai crate ini, tanpa logika konversi sendiri.

mod convert;
mod data;
mod error;
mod format;
mod picture;
mod registry;

pub use convert::{Outcome, Request, convert};
pub use error::{ConvertError, ErrorCode};
pub use format::{Detection, Format, detect};
pub use registry::{Engine, Operation, Options, Route, find_route, routes};
