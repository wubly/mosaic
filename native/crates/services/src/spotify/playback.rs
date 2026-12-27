//! Spotify playback (feature `spotify`). Which backend plays depends on the platform:
//! - Windows and macOS: librespot first; when it can't sign in or play, Spotify's Web Playback SDK
//!   in the system web view (`web`), or Spotify Soloist when that's picked in Settings.
//! - Linux: librespot decodes in-process and a custom sink hands the audio to whoever called
//!   `load` (the engine's push source). Accounts Spotify refuses librespot keys for can use
//!   Spotify Soloist instead (see `soloist`), picked when a Soloist key is saved.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::soloist::{Soloist, SoloistSettings, NOT_PAIRED};
use super::web::WebPlayer;
use crate::Services;
use anyhow::{anyhow, bail, Result};
use librespot_core::authentication::Credentials;
use librespot_core::cache::Cache;
use librespot_core::config::SessionConfig;
use librespot_core::session::Session;
use librespot_core::spotify_uri::SpotifyUri;
use librespot_metadata::{Metadata, Track};
use librespot_oauth::OAuthClientBuilder;
use librespot_playback::audio_backend::{Sink, SinkError, SinkResult};
use librespot_playback::config::{Bitrate, PlayerConfig};
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::NoOpVolume;
use librespot_playback::player::{Player, PlayerEvent};

static BACKEND: tokio::sync::Mutex<Option<SpotifyPlayback>> = tokio::sync::Mutex::const_new(None);

/// Counts track loads, so one still waiting for its player notices it was replaced or stopped.
static LOADS: AtomicU64 = AtomicU64::new(0);

/// A track load's place in line; see `begin_load`.
#[derive(Clone, Copy, Debug)]
pub struct Ticket(u64);

impl Ticket {
    pub fn current(self) -> bool {
        LOADS.load(Ordering::SeqCst) == self.0
    }
}

/// Starts a track load, replacing any still in progress.
pub fn begin_load() -> Ticket {
    Ticket(LOADS.fetch_add(1, Ordering::SeqCst) + 1)
}

/// Makes loads still in progress give up (Mosaic moved on from Spotify).
pub fn cancel_loads() {
    LOADS.fetch_add(1, Ordering::SeqCst);
}

/// How long librespot is left alone after it failed for a reason that may pass (network, a track
/// it can't get). A refused key is about the account and lasts until Mosaic restarts.
const LIBRESPOT_REST: Duration = Duration::from_secs(10 * 60);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10);

/// Why librespot isn't tried at the moment.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rest {
    Until(Instant),
    Session,
}

impl Rest {
    fn after(error: &str, now: Instant) -> Rest {
        if error == KEY_REFUSED || error == NEEDS_PREMIUM || error == NO_LOGIN {
            Rest::Session
        } else {
            Rest::Until(now + LIBRESPOT_REST)
        }
    }

    fn over(self, now: Instant) -> bool {
        matches!(self, Rest::Until(t) if now >= t)
    }
}

static RESTING: Mutex<Option<Rest>> = Mutex::new(None);

fn librespot_resting() -> bool {
    RESTING
        .lock()
        .ok()
        .and_then(|r| *r)
        .is_some_and(|r| !r.over(Instant::now()))
}

fn rest_librespot(rest: Option<Rest>) {
    if let Ok(mut slot) = RESTING.lock() {
        *slot = rest;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Librespot,
    Soloist,
    Web,
}

/// What plays when librespot can't, on platforms with a system web view.
fn fallback(soloist: &SoloistSettings) -> Kind {
    if soloist.enabled && soloist.configured() {
        Kind::Soloist
    } else {
        Kind::Web
    }
}

/// The backend to use now.
fn choose(web_platform: bool, soloist: &SoloistSettings, librespot_resting: bool) -> Kind {
    match (web_platform, librespot_resting) {
        (true, false) => Kind::Librespot,
        (true, true) => fallback(soloist),
        (false, _) if soloist.configured() => Kind::Soloist,
        (false, _) => Kind::Librespot,
    }
}

fn shut_down(backend: &SpotifyPlayback) {
    match backend {
        SpotifyPlayback::Librespot(l) => {
            l.stop();
            l.session.shutdown();
        }
        SpotifyPlayback::Soloist(s) => {
            s.stop();
            s.shutdown();
        }
        SpotifyPlayback::Web(w) => {
            w.stop();
            w.shutdown();
        }
    }
}

const REDIRECT: &str = "http://127.0.0.1:8898/login";
const SCOPES: [&str; 8] = [
    "streaming",
    "user-read-private",
    "user-read-email",
    "user-read-playback-state",
    "user-modify-playback-state",
    "user-library-read",
    "playlist-read-private",
    "user-top-read",
];
const AUDIO_CACHE_BYTES: u64 = 1024 * 1024 * 1024;

pub const UNAVAILABLE: &str = "This track isn't available on Spotify in your region";
pub const NEEDS_PREMIUM: &str = "Spotify playback needs Premium";
/// Spotify only hands librespot decryption keys to accounts that have recently used a legacy
/// (eSDK v1) device; newer accounts are refused for every track (librespot issue #1649).
pub const KEY_REFUSED: &str = "Spotify refused this account a playback key (newer accounts can't play through librespot). Set up Spotify Soloist in the Spotify tab to play Spotify tracks";

const NO_LOGIN: &str = "librespot isn't signed in to Spotify";

/// Where decoded audio goes: interleaved stereo f32 at 44.1 kHz.
#[derive(Clone)]
pub struct Target {
    pub write: Arc<dyn Fn(Vec<f32>) -> bool + Send + Sync>,
    pub finish: Arc<dyn Fn() + Send + Sync>,
    pub fail: Arc<dyn Fn(String) + Send + Sync>,
    /// Soloist moved on to another track by itself (the URI); called just before `finish`.
    pub moved: Arc<dyn Fn(String) + Send + Sync>,
}

type Shared = Arc<Mutex<Option<Target>>>;

struct EngineSink {
    target: Shared,
}

impl Sink for EngineSink {
    fn write(&mut self, packet: AudioPacket, converter: &mut Converter) -> SinkResult<()> {
        let AudioPacket::Samples(samples) = packet else {
            return Ok(());
        };
        let target = self
            .target
            .lock()
            .map_err(|_| SinkError::OnWrite("sink poisoned".into()))?
            .clone();
        let Some(target) = target else { return Ok(()) };
        // A dropped chunk (full queue after the timeout) means the deck is paused or gone; the
        // player is paused with it, so losing it is harmless.
        (target.write)(converter.f64_to_f32(&samples));
        Ok(())
    }
}

#[derive(Clone)]
pub struct Librespot {
    player: Arc<Player>,
    session: Session,
    target: Shared,
    /// The track loaded last.
    uri: Arc<Mutex<Option<String>>>,
}

/// Whichever backend is playing Spotify tracks.
#[derive(Clone)]
pub enum SpotifyPlayback {
    Librespot(Librespot),
    Soloist(Soloist),
    Web(WebPlayer),
}

/// Whether this platform plays Spotify through the system web view.
pub const USES_WEB_PLAYER: bool = cfg!(any(windows, target_os = "macos"));

impl SpotifyPlayback {
    /// Starts `uri` at `position_ms`; audio (or, for Soloist, a silent clock) goes to `target`.
    /// `context` (an album or playlist URI holding the track) lets the web player hand what
    /// follows to Spotify.
    pub fn load(
        &self,
        uri: &str,
        context: Option<&str>,
        position_ms: u32,
        target: Target,
    ) -> Result<()> {
        match self {
            Self::Librespot(l) => l.load(uri, position_ms, target),
            Self::Soloist(s) => s.load(uri, position_ms, target),
            Self::Web(w) => w.load(uri, context, position_ms, target),
        }
    }

    pub fn pause(&self) {
        match self {
            Self::Librespot(l) => l.pause(),
            Self::Soloist(s) => s.pause(),
            Self::Web(w) => w.pause(),
        }
    }

    pub fn resume(&self) {
        match self {
            Self::Librespot(l) => l.resume(),
            Self::Soloist(s) => s.resume(),
            Self::Web(w) => w.resume(),
        }
    }

    pub fn seek(&self, position_ms: u32) {
        match self {
            Self::Librespot(l) => l.seek(position_ms),
            Self::Soloist(s) => s.seek(position_ms),
            Self::Web(w) => w.seek(position_ms),
        }
    }

    /// Whether another backend can take over a track this one fails to start (see
    /// `Services::spotify_librespot_failed`).
    pub fn has_fallback(&self) -> bool {
        USES_WEB_PLAYER && matches!(self, Self::Librespot(_))
    }

    fn kind(&self) -> Kind {
        match self {
            Self::Librespot(_) => Kind::Librespot,
            Self::Soloist(_) => Kind::Soloist,
            Self::Web(_) => Kind::Web,
        }
    }

    fn alive(&self) -> bool {
        match self {
            Self::Librespot(l) => l.alive(),
            Self::Soloist(s) => s.alive(),
            Self::Web(w) => w.alive(),
        }
    }

    pub fn stop(&self) {
        match self {
            Self::Librespot(l) => l.stop(),
            Self::Soloist(s) => s.stop(),
            Self::Web(w) => w.stop(),
        }
    }

    /// librespot's audio runs through the deck (which applies the volume); Soloist's and the web
    /// player's don't.
    pub fn set_volume(&self, v: f64) {
        match self {
            Self::Soloist(s) => s.set_volume(v),
            Self::Web(w) => w.set_volume(v),
            Self::Librespot(_) => {}
        }
    }

    /// Spotify's own up-next tracks and the track they follow. librespot only ever plays the one
    /// track, so nothing follows it and Mosaic's autoplay takes over.
    pub fn queue(&self) -> (Option<String>, Vec<mosaic_core::model::Track>) {
        match self {
            Self::Librespot(l) => (l.uri.lock().ok().and_then(|u| u.clone()), Vec::new()),
            Self::Soloist(s) => s.queue(),
            Self::Web(w) => w.queue(),
        }
    }

    /// Asks Spotify to skip to its own next track; returns false where that isn't possible.
    pub fn skip_next(&self) -> bool {
        match self {
            Self::Librespot(_) => false,
            Self::Soloist(s) => {
                s.skip_next();
                true
            }
            Self::Web(w) => {
                w.skip_next();
                true
            }
        }
    }

    /// A one-line status for Settings once the backend is up.
    pub fn describe(&self) -> String {
        match self {
            Self::Librespot(_) => "Spotify plays through librespot".into(),
            Self::Soloist(s) if s.paired() => "Spotify Soloist is running and paired".into(),
            Self::Soloist(_) => NOT_PAIRED.into(),
            Self::Web(w) => w.describe(),
        }
    }
}

pub fn parse_uri(uri: &str) -> Option<SpotifyUri> {
    SpotifyUri::from_uri(uri).ok()
}

impl Librespot {
    /// False once Spotify dropped the connection; a new session is needed then.
    fn alive(&self) -> bool {
        !self.session.is_invalid() && !self.player.is_invalid()
    }

    /// Starts `uri` at `position_ms`; audio goes to `target`.
    pub fn load(&self, uri: &str, position_ms: u32, target: Target) -> Result<()> {
        let id = parse_uri(uri).ok_or_else(|| anyhow!("Not a Spotify track"))?;
        if let Ok(mut slot) = self.target.lock() {
            *slot = Some(target);
        }
        if let Ok(mut slot) = self.uri.lock() {
            *slot = Some(uri.to_string());
        }
        self.player.load(id, true, position_ms);
        Ok(())
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn resume(&self) {
        self.player.play();
    }

    pub fn seek(&self, position_ms: u32) {
        self.player.seek(position_ms);
    }

    pub fn stop(&self) {
        if let Ok(mut slot) = self.uri.lock() {
            *slot = None;
        }
        self.player.stop();
    }
}

/// Signs in to librespot in the browser.
async fn browser_login() -> Result<Credentials> {
    let client_id = SessionConfig::default().client_id;
    let token = tokio::task::spawn_blocking(move || {
        OAuthClientBuilder::new(&client_id, REDIRECT, SCOPES.to_vec())
            .open_in_browser()
            .build()
            .and_then(|c| c.get_access_token())
    })
    .await?
    .map_err(|e| anyhow!("Spotify sign-in failed: {e}"))?;
    Ok(Credentials::with_access_token(token.access_token))
}

impl Services {
    /// The playback backend, created on first use. Windows and macOS: librespot, or the
    /// fallback (web player or Soloist) while librespot can't play. Linux: Soloist when a
    /// Soloist key is saved, otherwise librespot. A backend that died (or a web player stopped
    /// while idle) is restarted.
    pub async fn spotify_playback(&self) -> Result<SpotifyPlayback> {
        let mut slot = BACKEND.lock().await;
        let soloist = self.soloist_settings();
        let mut kind = choose(USES_WEB_PLAYER, &soloist, librespot_resting());
        if let Some(current) = slot.as_ref() {
            if current.kind() == kind && current.alive() {
                return Ok(current.clone());
            }
            shut_down(current);
            *slot = None;
        }
        if USES_WEB_PLAYER && kind == Kind::Librespot {
            match self.create_playback(false).await {
                Ok(l) => {
                    let backend = SpotifyPlayback::Librespot(l);
                    *slot = Some(backend.clone());
                    return Ok(backend);
                }
                Err(e) => {
                    self.spotify_librespot_failed(&e.to_string());
                    kind = fallback(&soloist);
                }
            }
        }
        let backend = self.start_backend(kind, &soloist).await?;
        *slot = Some(backend.clone());
        Ok(backend)
    }

    async fn start_backend(
        &self,
        kind: Kind,
        soloist: &SoloistSettings,
    ) -> Result<SpotifyPlayback> {
        Ok(match kind {
            Kind::Web => SpotifyPlayback::Web(self.start_web_player().await?),
            Kind::Soloist => SpotifyPlayback::Soloist(self.start_soloist(soloist).await?),
            Kind::Librespot => SpotifyPlayback::Librespot(self.create_playback(true).await?),
        })
    }

    /// librespot couldn't start or play a track: the next `spotify_playback` is the fallback.
    pub fn spotify_librespot_failed(&self, error: &str) {
        let rest = Rest::after(error, Instant::now());
        tracing::info!("spotify: librespot can't play ({error}), using the fallback: {rest:?}");
        rest_librespot(Some(rest));
    }

    /// Lets librespot be tried again (its sign-in or the account changed).
    pub fn spotify_librespot_retry(&self) {
        rest_librespot(None);
    }

    /// Signs in to librespot in the browser and makes it the backend.
    pub async fn spotify_librespot_sign_in(&self) -> Result<SpotifyPlayback> {
        let credentials = browser_login().await?;
        let mut slot = BACKEND.lock().await;
        let backend = SpotifyPlayback::Librespot(self.librespot_with(credentials).await?);
        if let Some(old) = slot.replace(backend.clone()) {
            shut_down(&old);
        }
        self.spotify_librespot_retry();
        Ok(backend)
    }

    /// Starts Soloist right away, whichever backend is up, so it can be paired.
    pub async fn spotify_start_soloist(&self) -> Result<SpotifyPlayback> {
        let mut slot = BACKEND.lock().await;
        if let Some(old) = slot.take() {
            shut_down(&old);
        }
        let backend = self
            .start_backend(Kind::Soloist, &self.soloist_settings())
            .await?;
        *slot = Some(backend.clone());
        Ok(backend)
    }

    /// The backend if one is already running; never starts one.
    pub async fn spotify_playback_current(&self) -> Option<SpotifyPlayback> {
        BACKEND.lock().await.clone()
    }

    /// The Spotify Connect device id of Mosaic's own player, if one is running.
    pub async fn spotify_own_device(&self) -> Option<String> {
        match BACKEND.lock().await.as_ref()? {
            SpotifyPlayback::Web(w) => w.device_id(),
            _ => None,
        }
    }

    /// Drops the current backend (after Soloist settings change) so the next use starts afresh.
    pub async fn spotify_playback_reset(&self) {
        if let Some(current) = BACKEND.lock().await.take() {
            shut_down(&current);
        }
    }

    /// Starts librespot with its saved sign-in. Without one, `interactive` opens the browser;
    /// otherwise it fails at once, so playing a track never pops up a login page when there's a
    /// fallback. (Mosaic's own Spotify sign-in can't stand in: librespot can connect with it, but
    /// Spotify then refuses it the track data, whichever client id it uses.)
    async fn create_playback(&self, interactive: bool) -> Result<Librespot> {
        match self.librespot_cache()?.credentials() {
            Some(saved) if interactive => self.librespot_with(saved).await,
            Some(saved) => self.librespot_timed(saved).await,
            None if interactive => self.librespot_with(browser_login().await?).await,
            None => Err(anyhow!(NO_LOGIN)),
        }
    }

    /// Whether librespot has a sign-in to use.
    pub fn librespot_signed_in(&self) -> bool {
        self.librespot_cache()
            .is_ok_and(|c| c.credentials().is_some())
    }

    async fn librespot_timed(&self, credentials: Credentials) -> Result<Librespot> {
        tokio::time::timeout(LOGIN_TIMEOUT, self.librespot_with(credentials))
            .await
            .map_err(|_| anyhow!("Spotify didn't answer librespot in time"))?
    }

    fn librespot_cache(&self) -> Result<Cache> {
        Cache::new(
            Some(self.inner.dirs.file("librespot")),
            None,
            Some(self.inner.dirs.images().with_file_name("librespot-audio")),
            Some(AUDIO_CACHE_BYTES),
        )
        .map_err(|e| anyhow!("Could not open the Spotify cache: {e}"))
    }

    async fn librespot_with(&self, credentials: Credentials) -> Result<Librespot> {
        let cache = self.librespot_cache()?;
        let session = Session::new(SessionConfig::default(), Some(cache));
        session.connect(credentials, true).await.map_err(|e| {
            let msg = e.to_string();
            if msg.to_lowercase().contains("premium") {
                anyhow!(NEEDS_PREMIUM)
            } else if msg.to_lowercase().contains("credentials") {
                anyhow!(NO_LOGIN)
            } else {
                anyhow!("Could not connect to Spotify: {msg}")
            }
        })?;
        // Connecting isn't enough: Spotify may still refuse this sign-in its track data, which
        // would look like every track being unavailable. Forget such a sign-in.
        if let Err(e) = session.login5().auth_token().await {
            session.shutdown();
            if e.to_string().contains("INVALID_CREDENTIALS") {
                self.librespot_forget();
                bail!(NO_LOGIN);
            }
            bail!("Could not sign in to librespot: {e}");
        }

        let target: Shared = Arc::default();
        let sink_target = Arc::clone(&target);
        let probe_session = session.clone();
        let own_session = session.clone();
        let player = Player::new(
            PlayerConfig {
                bitrate: Bitrate::Bitrate320,
                gapless: true,
                normalisation: false,
                ..PlayerConfig::default()
            },
            session,
            Box::new(NoOpVolume),
            move || {
                Box::new(EngineSink {
                    target: sink_target,
                })
            },
        );

        let mut events = player.get_player_event_channel();
        let event_target = Arc::clone(&target);
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                let current = event_target.lock().ok().and_then(|t| t.clone());
                let Some(t) = current else { continue };
                match event {
                    PlayerEvent::EndOfTrack { .. } => (t.finish)(),
                    PlayerEvent::Unavailable { track_id, .. } => {
                        // librespot reports a refused key as a generic load failure, so ask for
                        // the key ourselves to tell the two apart.
                        let session = probe_session.clone();
                        tokio::spawn(async move {
                            let refused = audio_key_refused(&session, &track_id).await;
                            (t.fail)(if refused { KEY_REFUSED } else { UNAVAILABLE }.into());
                        });
                    }
                    _ => {}
                }
            }
        });
        Ok(Librespot {
            player,
            session: own_session,
            target,
            uri: Arc::default(),
        })
    }
}

/// True when Spotify serves the track's metadata but refuses its decryption key. Any other
/// failure (no metadata, no files) is left to the generic "unavailable" message.
async fn audio_key_refused(session: &Session, uri: &SpotifyUri) -> bool {
    let SpotifyUri::Track { id } = uri else {
        return false;
    };
    let Ok(track) = Track::get(session, uri).await else {
        return false;
    };
    let Some(&file) = track.files.values().next() else {
        return false;
    };
    session.audio_key().request(*id, file).await.is_err()
}

#[cfg(test)]
#[path = "../../tests/unit/spotify/playback.rs"]
mod tests;
