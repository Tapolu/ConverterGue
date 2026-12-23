use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{ConvertError, ErrorCode, lang::tr};

/// Penanda batal yang bisa dibagi antar thread.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub(crate) fn check(&self) -> Result<(), ConvertError> {
        if self.is_cancelled() {
            Err(ConvertError::new(
                ErrorCode::Cancelled,
                tr!("dibatalkan", "cancelled"),
            ))
        } else {
            Ok(())
        }
    }

    pub(crate) fn guard<T>(&self, inner: T) -> Guarded<T> {
        Guarded {
            inner,
            token: self.clone(),
        }
    }
}

/// Menghentikan decoder/encoder pada baca atau tulis berikutnya setelah dibatalkan.
pub(crate) struct Guarded<T> {
    inner: T,
    token: CancelToken,
}

impl<T> Guarded<T> {
    fn live(&mut self) -> io::Result<&mut T> {
        if self.token.is_cancelled() {
            return Err(io::Error::other("dibatalkan"));
        }
        Ok(&mut self.inner)
    }
}

impl<T: Read> Read for Guarded<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.live()?.read(buf)
    }
}

impl<T: Seek> Seek for Guarded<T> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.live()?.seek(pos)
    }
}

impl<T: Write> Write for Guarded<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.live()?.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.live()?.flush()
    }
}
