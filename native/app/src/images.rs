use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use iced::widget::image::Handle;

const FADE: Duration = Duration::from_millis(150);
/// Decoded handles kept around. Past this, the ones drawn longest ago are dropped (they reload
/// from the services' memory or disk cache if they come back into view).
const CAPACITY: usize = 160;
/// Never drop something drawn this recently, even over capacity.
const KEEP_RECENT: Duration = Duration::from_secs(3);
/// Handles nothing has drawn for this long are dropped even under capacity, so memory goes
/// back down after browsing; coming back reloads them from the services' caches.
const IDLE_EXPIRY: Duration = Duration::from_secs(60);
/// How often idle handles are looked for (only while there are any).
pub const TRIM_EVERY: Duration = Duration::from_secs(20);

pub type Key = (String, u32);

type Wake = (
    tokio::sync::mpsc::UnboundedSender<()>,
    std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<()>>>,
);

/// Wakes the app when `view` asks for artwork. Without it a request made while drawing waited
/// for the next event of any kind (a mouse move), so covers that came in with search results
/// stayed placeholders until the pointer moved.
static WAKE: std::sync::OnceLock<Wake> = std::sync::OnceLock::new();

fn wake() -> &'static Wake {
    WAKE.get_or_init(|| {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        (tx, std::sync::Mutex::new(Some(rx)))
    })
}

/// A message stream that fires whenever `view` asked for artwork (for a subscription).
pub fn requests() -> impl iced::futures::Stream<Item = ()> {
    use iced::futures::SinkExt;
    iced::stream::channel(8, async |mut output| {
        let Some(mut rx) = wake().1.lock().ok().and_then(|mut r| r.take()) else {
            return std::future::pending::<()>().await;
        };
        while rx.recv().await.is_some() {
            // Several requests in one draw need one wake-up.
            while rx.try_recv().is_ok() {}
            if output.send(()).await.is_err() {
                break;
            }
        }
    })
}

struct Entry {
    handle: Handle,
    loaded: Instant,
    /// Last time `view` drew it.
    used: std::cell::Cell<Instant>,
}

/// Decoded artwork handles. `view` can't start work, so it records what it wants in `wanted`
/// and the app drains that after each update.
#[derive(Default)]
pub struct ImageCache {
    ready: HashMap<Key, Entry>,
    requested: RefCell<HashSet<Key>>,
    wanted: RefCell<Vec<Key>>,
    /// The newest draw: what that drew is on screen now, however long ago it was.
    latest: std::cell::Cell<Option<Instant>>,
}

impl ImageCache {
    /// The cached handle and its fade-in opacity, or `None` (and a load request).
    pub fn art(&self, src: &str, px: u32, now: Instant) -> Option<(Handle, f32)> {
        if src.is_empty() {
            return None;
        }
        let key = (src.to_string(), px);
        if self.latest.get().is_none_or(|l| now > l) {
            self.latest.set(Some(now));
        }
        match self.ready.get(&key) {
            Some(e) => {
                e.used.set(now);
                let t = now.saturating_duration_since(e.loaded).as_secs_f32() / FADE.as_secs_f32();
                let opacity = if crate::anim::reduced_motion() {
                    1.0
                } else {
                    t.clamp(0.0, 1.0)
                };
                Some((e.handle.clone(), opacity))
            }
            None => {
                if self.requested.borrow_mut().insert(key.clone()) {
                    self.wanted.borrow_mut().push(key);
                    let _ = wake().0.send(());
                }
                // While this size loads, the same picture at another size stands in (the
                // player bar's thumbnail for Now Playing's cover), so it doesn't flash to a
                // placeholder.
                self.ready
                    .iter()
                    .filter(|((s, _), _)| s == src)
                    .max_by_key(|((_, px), _)| *px)
                    .map(|(_, e)| {
                        e.used.set(now);
                        (e.handle.clone(), 1.0)
                    })
            }
        }
    }

    pub fn has_wanted(&self) -> bool {
        !self.wanted.borrow().is_empty()
    }

    pub fn take_wanted(&self) -> Vec<Key> {
        std::mem::take(&mut *self.wanted.borrow_mut())
    }

    pub fn insert(&mut self, key: Key, handle: Handle, now: Instant) {
        self.ready.insert(
            key,
            Entry {
                handle,
                loaded: now,
                used: std::cell::Cell::new(now),
            },
        );
        self.trim(now);
    }

    /// Drops the least recently drawn handles once over capacity.
    fn trim(&mut self, now: Instant) {
        if self.ready.len() <= CAPACITY {
            return;
        }
        let mut by_age: Vec<(Instant, Key)> = self
            .ready
            .iter()
            .filter(|(_, e)| now.saturating_duration_since(e.used.get()) > KEEP_RECENT)
            .map(|(k, e)| (e.used.get(), k.clone()))
            .collect();
        by_age.sort_by_key(|(used, _)| *used);
        let excess = self.ready.len() - CAPACITY * 3 / 4;
        let mut requested = self.requested.borrow_mut();
        for (_, key) in by_age.into_iter().take(excess) {
            self.ready.remove(&key);
            requested.remove(&key);
        }
    }

    /// A handle over shared pixels, without copying them.
    pub fn handle_for(img: std::sync::Arc<::image::RgbaImage>) -> Handle {
        struct Pixels(std::sync::Arc<::image::RgbaImage>);
        impl AsRef<[u8]> for Pixels {
            fn as_ref(&self) -> &[u8] {
                self.0.as_raw()
            }
        }
        let (w, h) = img.dimensions();
        Handle::from_rgba(w, h, bytes::Bytes::from_owner(Pixels(img)))
    }

    pub fn is_empty(&self) -> bool {
        self.ready.is_empty()
    }

    /// Drops handles not drawn for `IDLE_EXPIRY`; returns how many went. What the latest draw
    /// showed stays: the window may simply not have been redrawn in a while.
    pub fn expire(&mut self, now: Instant) -> usize {
        let before = self.ready.len();
        let latest = self.latest.get();
        let mut requested = self.requested.borrow_mut();
        self.ready.retain(|key, e| {
            let used = e.used.get();
            let keep = Some(used) == latest || now.saturating_duration_since(used) < IDLE_EXPIRY;
            if !keep {
                requested.remove(key);
            }
            keep
        });
        before - self.ready.len()
    }

    pub fn is_fading(&self, now: Instant) -> bool {
        self.ready
            .values()
            .any(|e| now.saturating_duration_since(e.loaded) < FADE)
    }
}

#[cfg(test)]
#[path = "../tests/unit/images.rs"]
mod tests;
