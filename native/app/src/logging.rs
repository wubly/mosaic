//! `tracing` to stderr and `<cache>/mosaic.log` (rotated at 5 MB). `MOSAIC_LOG` sets the filter.
//! Also watches iced's log for a window that can no longer draw (see `PresentWatch`).

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mosaic_core::storage::Dirs;
use tracing::field::{Field, Visit};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

const LIMIT: u64 = 5 * 1024 * 1024;

/// Failed presents within `STORM_WINDOW` that mean the window will never draw again.
const STORM_FAILURES: u32 = 30;
const STORM_WINDOW: Duration = Duration::from_secs(1);
/// Time a rebuilt window gets before it may be rebuilt again.
const REBUILD_COOLDOWN: Duration = Duration::from_secs(10);

struct Rotating {
    path: PathBuf,
    file: Option<File>,
    written: u64,
}

impl Rotating {
    fn open(path: PathBuf) -> Rotating {
        let written = std::fs::metadata(&path).map_or(0, |m| m.len());
        let mut log = Rotating {
            path,
            file: None,
            written,
        };
        if written >= LIMIT {
            log.rotate();
        } else {
            log.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log.path)
                .ok();
        }
        log
    }

    fn rotate(&mut self) {
        let old = self.path.with_extension("log.1");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&self.path, old);
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok();
        self.written = 0;
    }
}

#[derive(Clone)]
struct Tee(Arc<Mutex<Rotating>>);

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Ok(mut log) = self.0.lock() {
            if log.written >= LIMIT {
                log.rotate();
            }
            if let Some(f) = &mut log.file {
                let _ = f.write_all(buf);
            }
            log.written += buf.len() as u64;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stderr().flush()
    }
}

impl<'a> MakeWriter<'a> for Tee {
    type Writer = Tee;

    fn make_writer(&'a self) -> Tee {
        self.clone()
    }
}

/// Counts iced's "when presenting surface" errors. iced logs a failed present and asks for the
/// next frame at once; when the GPU device is gone (Windows can reset the graphics driver while
/// the PC sleeps) every present fails, thousands a second, and the window never draws again.
/// iced never replaces a lost device, but builds a new one when a window opens after the last
/// one closed, so a storm of failures asks the app to rebuild its window.
#[derive(Default)]
struct Storm {
    started: Option<Instant>,
    count: u32,
    fired: Option<Instant>,
}

impl Storm {
    /// One failed present; `true` when the window should be rebuilt.
    fn failed(&mut self, now: Instant) -> bool {
        if self
            .fired
            .is_some_and(|f| now.saturating_duration_since(f) < REBUILD_COOLDOWN)
        {
            return false;
        }
        match self.started {
            Some(s) if now.saturating_duration_since(s) < STORM_WINDOW => self.count += 1,
            _ => {
                self.started = Some(now);
                self.count = 1;
            }
        }
        if self.count < STORM_FAILURES {
            return false;
        }
        self.fired = Some(now);
        self.started = None;
        true
    }
}

#[derive(Default)]
struct PresentWatch(Mutex<Storm>);

impl<S: tracing::Subscriber> Layer<S> for PresentWatch {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let mut seen = PresentFailed(false);
        event.record(&mut seen);
        if seen.0 && self.0.lock().is_ok_and(|mut s| s.failed(Instant::now())) {
            let _ = crate::external::sender().send(crate::external::External::GraphicsLost);
        }
    }
}

struct PresentFailed(bool);

impl Visit for PresentFailed {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 |= value.contains("when presenting surface");
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 |= format!("{value:?}").contains("when presenting surface");
        }
    }
}

pub fn init(dirs: &Dirs) {
    let cache = dirs
        .images()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(&cache);
    let tee = Tee(Arc::new(Mutex::new(Rotating::open(
        cache.join("mosaic.log"),
    ))));
    let filter = EnvFilter::try_from_env("MOSAIC_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    let fmt = tracing_subscriber::fmt::layer()
        .with_writer(tee)
        .with_ansi(false)
        .with_filter(filter);
    let watch = PresentWatch::default()
        .with_filter(Targets::new().with_target("iced_winit", tracing::Level::ERROR));
    let _ = tracing_subscriber::registry()
        .with(fmt)
        .with(watch)
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_logs_rotate_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mosaic.log");
        std::fs::write(&path, vec![b'x'; LIMIT as usize + 1]).unwrap();
        let log = Rotating::open(path.clone());
        assert_eq!(log.written, 0);
        assert!(dir.path().join("mosaic.log.1").exists());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    }

    #[test]
    fn a_storm_of_failed_presents_rebuilds_once_per_cooldown() {
        let mut storm = Storm::default();
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        // A few failures, spread out, are left to iced.
        for i in 0..100 {
            assert!(!storm.failed(ms(i * 100)));
        }
        let t2 = 20_000;
        let fired: Vec<bool> = (0..STORM_FAILURES as u64)
            .map(|i| storm.failed(ms(t2 + i)))
            .collect();
        assert_eq!(fired.iter().filter(|f| **f).count(), 1);
        assert!(fired[STORM_FAILURES as usize - 1]);
        // The rebuilt window gets time before another rebuild.
        for i in 0..100 {
            assert!(!storm.failed(ms(t2 + 100 + i)));
        }
        let again = t2 + REBUILD_COOLDOWN.as_millis() as u64 + 100;
        let refired = (0..STORM_FAILURES as u64).any(|i| storm.failed(ms(again + i)));
        assert!(refired);
    }

    #[test]
    fn small_logs_append() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mosaic.log");
        std::fs::write(&path, "old\n").unwrap();
        let log = Rotating::open(path);
        assert_eq!(log.written, 4);
        assert!(!dir.path().join("mosaic.log.1").exists());
    }
}
