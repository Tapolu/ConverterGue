use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
};

use crate::{ConvertError, ErrorCode, lang::tr};

type OnProgress = Box<dyn Fn(u8) + Send + Sync>;

/// Penghubung ke satu pekerjaan: membatalkan, dan melaporkan progres kalau mesinnya bisa.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<Shared>);

#[derive(Default)]
struct Shared {
    cancelled: AtomicBool,
    percent: AtomicU8,
    steps: AtomicUsize,
    on_progress: Option<OnProgress>,
}

impl CancelToken {
    /// `on_progress` menerima 1-99, hanya saat angkanya naik.
    /// 100 tidak pernah dikirim karena hasilnya masih harus diperiksa dan disimpan.
    pub fn with_progress(on_progress: impl Fn(u8) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            on_progress: Some(Box::new(on_progress)),
            ..Shared::default()
        }))
    }

    /// Berapa kali kemajuan dilaporkan, termasuk yang persennya tidak naik.
    pub(crate) fn steps(&self) -> usize {
        self.0.steps.load(Ordering::Relaxed)
    }

    pub(crate) fn report(&self, fraction: f64) {
        self.0.steps.fetch_add(1, Ordering::Relaxed);
        let percent = (fraction * 100.0).clamp(0.0, 99.0) as u8;
        if percent > self.0.percent.fetch_max(percent, Ordering::Relaxed)
            && let Some(notify) = &self.0.on_progress
        {
            notify(percent);
        }
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::Relaxed)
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
