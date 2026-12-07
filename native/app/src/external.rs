//! Events from background threads (engine, media keys, tray, other instances) funnelled into one
//! iced subscription.

use std::sync::{Mutex, OnceLock};

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

#[derive(Debug, Clone)]
pub enum External {
    Engine(mosaic_audio::Event),
    Media(mosaic_platform::media_controls::MediaCommand),
    Tray(mosaic_platform::tray::TrayAction),
    /// A line from another launch (`focus` or `open <path>`).
    Instance(String),
    /// The window stopped drawing for good, usually because the GPU device was lost
    /// (`logging::PresentWatch`); it has to be closed and opened again.
    GraphicsLost,
    /// Spotify (Soloist) moved on from one track URI to another by itself.
    #[cfg_attr(not(feature = "spotify"), allow(dead_code))]
    SpotifyMoved {
        from: String,
        to: String,
    },
}

static SENDER: OnceLock<UnboundedSender<External>> = OnceLock::new();
static RECEIVER: Mutex<Option<UnboundedReceiver<External>>> = Mutex::new(None);

pub fn sender() -> UnboundedSender<External> {
    SENDER
        .get_or_init(|| {
            let (tx, rx) = unbounded_channel();
            if let Ok(mut slot) = RECEIVER.lock() {
                *slot = Some(rx);
            }
            tx
        })
        .clone()
}

/// Taken once by the subscription; later calls get `None`.
pub fn take_receiver() -> Option<UnboundedReceiver<External>> {
    sender();
    RECEIVER.lock().ok()?.take()
}
