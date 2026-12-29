//! Spotify playback through Spotify Soloist, the official headless client, for accounts that
//! Spotify no longer gives librespot decryption keys (see `playback::KEY_REFUSED`).
//!
//! Soloist plays to the system audio server itself, so Mosaic only drives it: the daemon is
//! spawned with a local WebSocket, commands go out as JSON, and playback events come back. The
//! engine still gets a push source, fed with silence paced by Soloist's own position, so the
//! deck's clock, seeking and end-of-track handling work unchanged. EQ, leveling and the
//! visualizer don't see Soloist's audio.
//!
//! Soloist may not be redistributed, so Mosaic doesn't ship it: it downloads Spotify's own build
//! from Spotify when it's needed (`soloist_install`), and again when that build expires. Each
//! user needs their own API key (see `SoloistSettings`).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use super::playback::Target;
use crate::Services;
use mosaic_core::model::Track;
use mosaic_core::storage::{read_json, write_json_atomic};

const SETTINGS_FILE: &str = "soloist.json";
pub const DEVICE_NAME: &str = "Mosaic";
/// Where the user makes their API key.
pub const KEY_URL: &str = "https://developer.spotify.com/dashboard/soloist";
const BUILDS: &str = "https://soloist-builds.spotifycdn.com";
/// Builds are 10 to 15 MB; anything near this isn't one.
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;
const EXE: &str = if cfg!(windows) {
    "soloist.exe"
} else {
    "soloist"
};
pub const NOT_PAIRED: &str = "Spotify Soloist isn't paired yet. Open Spotify on your phone or computer (same network), open the devices menu, pick \u{201c}Mosaic\u{201d}, then press play here again";
const EXPIRED: &str =
    "Your Spotify Soloist build has expired (they last 90 days). Update it in the Spotify settings";
const STOPPED: &str = "Spotify Soloist stopped unexpectedly";

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the up-next list is asked for again, on top of Soloist's own announcements.
const QUEUE_REFRESH: Duration = Duration::from_secs(5);
/// How long signing back in may take when Soloist says it's restoring a session (10 s measured).
const RESTORE_TIMEOUT: Duration = Duration::from_secs(25);
/// How long an unpaired Soloist gets to say otherwise.
const PAIRED_WAIT: Duration = Duration::from_secs(3);
const LOAD_TIMEOUT: Duration = Duration::from_secs(20);
/// A refused start seek is sent again this often, this many times (8 s in all).
const SEEK_RETRY_WAIT: Duration = Duration::from_millis(250);
const SEEK_RETRIES: u8 = 32;
/// Interleaved stereo f32 at the push source's 44.1 kHz: about 46 ms per chunk.
const CHUNK_FRAMES: usize = 2048;
const RATE: f64 = 44_100.0;
/// How far the silent feed may run ahead of Soloist's position. Enough that ordinary jitter in
/// the feed never starves the deck (which would show the track as loading).
const LEAD_SECS: f64 = 0.6;

/// What the user configured. Stored apart from `config.json` because the key is a secret.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SoloistSettings {
    /// Path to the `soloist` executable; empty means the copy Mosaic downloaded, then `PATH` and
    /// `~/.local/bin`.
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub api_key: String,
}

impl SoloistSettings {
    /// Soloist is used once it has a key.
    pub fn configured(&self) -> bool {
        !self.api_key.trim().is_empty()
    }
}

impl Services {
    pub fn soloist_settings(&self) -> SoloistSettings {
        read_json(&self.inner.dirs.file(SETTINGS_FILE))
    }

    pub fn soloist_save(&self, settings: &SoloistSettings) -> Result<()> {
        let path = self.inner.dirs.file(SETTINGS_FILE);
        let clean = SoloistSettings {
            path: settings.path.trim().to_string(),
            api_key: settings.api_key.trim().to_string(),
        };
        write_json_atomic(&path, &clean)?;
        super::playback::retry_soloist();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

/// Spotify's current build for an OS and architecture (the names Rust uses), if it makes one.
fn build_file(os: &str, arch: &str) -> Option<&'static str> {
    Some(match (os, arch) {
        // Windows on ARM runs x64 programs.
        ("windows", "x86_64" | "aarch64") => "soloist_release_windows_x86_64.zip",
        ("macos", "aarch64") => "soloist_release_osx_arm64.tar.gz",
        ("linux", "x86_64") => "soloist_release_x86_64.tar.gz",
        ("linux", "aarch64") => "soloist_release_arm64.tar.gz",
        ("linux", "arm") => "soloist_release_arm32.tar.gz",
        _ => return None,
    })
}

/// Keeps a console program from flashing a window on Windows.
fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Unpacks a Soloist archive into `dir` with the system's `tar` (part of Windows since 10, where
/// it reads zip files too).
async fn unpack(archive: &Path, dir: &Path) -> Result<()> {
    let tar = match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => Path::new(&root).join("System32").join("tar.exe"),
        _ => PathBuf::from("tar"),
    };
    let out = hidden(
        Command::new(tar)
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(dir)
            .stdin(Stdio::null())
            .kill_on_drop(true),
    )
    .output()
    .await
    .map_err(|e| anyhow!("Could not unpack Spotify Soloist: {e}"))?;
    if !out.status.success() {
        bail!(
            "Could not unpack Spotify Soloist: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// The configured binary, or `soloist` on `PATH`, or the documented install locations.
pub fn find_binary(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = expand_home(configured);
        return is_executable(&p).then_some(p);
    }
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).map(|d| d.join(EXE)).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(Path::new(&home).join(".local/bin/soloist"));
    }
    candidates.push(PathBuf::from("/usr/local/bin/soloist"));
    candidates.into_iter().find(|p| is_executable(p))
}

fn expand_home(p: &str) -> PathBuf {
    match (p.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(p),
    }
}

fn is_executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// What the event handler wants done after an event.
#[derive(Debug, PartialEq)]
enum Action {
    None,
    /// The loaded track started: apply the requested start position.
    Seek(u32),
    /// Soloist refused that seek; send it again shortly.
    RetrySeek(u32),
    /// The loaded track ended (or Soloist moved on): finish the source and stop autoplay.
    Finish,
    /// Our track already finished and Soloist has since started another one by itself.
    Follow,
    Fail(String),
}

/// Soloist's playback position, anchored to when we heard it.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    secs: f64,
    at: Instant,
    speed: f64,
}

impl Anchor {
    /// Playback rate while playing. Soloist doesn't always report one (or reports 0), and a
    /// stalled clock stalls the feed, so playing always means moving.
    fn rate(&self) -> f64 {
        if self.speed > 0.0 {
            self.speed
        } else {
            1.0
        }
    }
}

/// The track URI an event is about, wherever this Soloist build puts it: the usual spots
/// first, then any track URI in the event outside its queue/next/previous lists.
fn event_uri(ev: &Value) -> Option<String> {
    fn scan(v: &Value) -> Option<String> {
        match v {
            Value::String(s) if s.starts_with("spotify:track:") => Some(s.clone()),
            Value::Object(map) => map
                .iter()
                .filter(|(k, _)| {
                    !["queue", "next", "prev", "upcoming", "context"]
                        .iter()
                        .any(|x| k.contains(x))
                })
                .find_map(|(_, v)| scan(v)),
            _ => None,
        }
    }
    [
        &ev["item"]["uri"],
        &ev["track"]["uri"],
        &ev["item"]["track"]["uri"],
        &ev["uri"],
    ]
    .into_iter()
    .find_map(|v| v.as_str().filter(|s| s.starts_with("spotify:")))
    .map(str::to_string)
    .or_else(|| scan(ev))
}

/// Upcoming tracks from a `queue_changed` message, in order, built from the metadata Soloist
/// sends along (title, artists, album, cover, length) so showing them needs no Web API calls.
/// A track without a name in it comes back with an empty title.
fn queue_tracks(ev: &Value) -> Vec<Track> {
    fn walk(v: &Value, out: &mut Vec<Track>) {
        match v {
            Value::Object(map) => {
                if let Some(uri) = map.get("uri").and_then(Value::as_str) {
                    if uri.starts_with("spotify:track:") {
                        out.push(track_from_item(v, uri));
                        return;
                    }
                }
                for v in map.values() {
                    walk(v, out);
                }
            }
            Value::Array(list) => list.iter().for_each(|v| walk(v, out)),
            Value::String(s) if s.starts_with("spotify:track:") => {
                out.push(track_from_item(&Value::Null, s));
            }
            _ => {}
        }
    }
    // Soloist 1.4 sends `upcoming` beside `previous` (what already played). Never fall back to
    // walking the whole event: that mixes the history into "up next".
    let Some(list) = ["upcoming", "next_tracks", "tracks", "queue", "items"]
        .into_iter()
        .find_map(|k| ev.get(k).filter(|v| v.is_array()))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(list, &mut out);
    out
}

/// A Spotify track from one of Soloist's entity objects (`uri` plus `decorations`).
fn track_from_item(item: &Value, uri: &str) -> Track {
    let deco = &item["decorations"];
    let name = |v: &Value| {
        v["identity"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let artists: Vec<String> = deco["creators"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| name(&c["entity"]["decorations"]))
        .filter(|n| !n.is_empty())
        .collect();
    let cover = |sizes: &[&str]| {
        let list = deco["visual_identity"]["cover"].as_array();
        sizes
            .iter()
            .find_map(|size| {
                list.into_iter()
                    .flatten()
                    .find(|c| c["size"].as_str() == Some(size))
                    .and_then(|c| c["url"].as_str())
            })
            .unwrap_or_default()
            .to_string()
    };
    let id = uri.rsplit(':').next().unwrap_or_default();
    let v = json!({
        "id": format!("sp:{id}"),
        "source": "spotify",
        "uri": uri,
        "title": name(deco),
        "artist": if artists.is_empty() { "Unknown".to_string() } else { artists.join(", ") },
        "album": name(&deco["parent"]["entity"]["decorations"]),
        "artwork": cover(&["xlarge", "large", "default"]),
        "thumb": cover(&["default", "large", "small"]),
        "duration": deco["playback"]["duration_ms"].as_u64()
            .or_else(|| item["playback"]["duration_ms"].as_u64())
            .unwrap_or(0),
        "permalink": format!("https://open.spotify.com/track/{id}"),
    });
    serde_json::from_value(v).unwrap_or_else(|_| unreachable!("a valid track"))
}

/// `Target::moved`: tells Mosaic which track Soloist moved on to.
type MovedFn = Arc<dyn Fn(String) + Send + Sync>;

/// Playback state mirrored from Soloist's events, plus the track Mosaic asked for.
struct Tracker {
    logged_in: bool,
    is_active: bool,
    alive: bool,
    status: String,
    uri: Option<String>,
    anchor: Anchor,
    /// Bumped on every load/stop so stale feeders and timeouts bow out.
    gen: u64,
    want: Option<String>,
    target: Option<Target>,
    started: bool,
    start_ms: u32,
    /// The start position still to be reached, and how many refusals are left to retry. Soloist
    /// refuses to seek (`seek_to_restricted`) a track that has only just started.
    start_seek: Option<(u32, u8)>,
    /// Where the silent feed is, in track seconds.
    fed: f64,
    /// The volume Mosaic last set (0..=100).
    volume: Option<u8>,
    /// Soloist's own up-next list, from the last `queue_changed`.
    queue: Vec<Track>,
    /// When the up-next list was last asked for.
    queue_asked: Option<Instant>,
    /// After our track finished without Soloist naming a successor yet (it went idle or was
    /// still between tracks): the finished URI and whom to tell once another track plays.
    follow: Option<(String, MovedFn)>,
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker {
            logged_in: false,
            is_active: false,
            alive: true,
            status: "idle".into(),
            uri: None,
            anchor: Anchor {
                secs: 0.0,
                at: Instant::now(),
                speed: 0.0,
            },
            gen: 0,
            want: None,
            target: None,
            started: false,
            start_ms: 0,
            start_seek: None,
            fed: 0.0,
            volume: None,
            queue: Vec::new(),
            queue_asked: None,
            follow: None,
        }
    }
}

/// The position in an event: under `position`, or at the top level.
fn event_position(ev: &Value) -> Option<Anchor> {
    read_position(&ev["position"]).or_else(|| read_position(ev))
}

fn read_position(v: &Value) -> Option<Anchor> {
    let ms = v.get("position_ms")?.as_f64()?;
    let speed = v.get("speed").and_then(Value::as_f64).unwrap_or(1.0);
    Some(Anchor {
        secs: ms / 1000.0,
        at: Instant::now(),
        speed,
    })
}

impl Tracker {
    fn playing(&self) -> bool {
        self.status == "playing"
    }

    /// Soloist's position now: running while it plays, held while it doesn't.
    fn position(&self) -> f64 {
        if self.playing() {
            self.anchor.secs + self.anchor.at.elapsed().as_secs_f64() * self.anchor.rate()
        } else {
            self.anchor.secs
        }
    }

    /// Changes the play status, keeping the position continuous across the change.
    fn set_status(&mut self, status: &str) {
        if status == self.status {
            return;
        }
        let secs = self.position();
        self.status = status.to_string();
        self.anchor = Anchor {
            secs,
            at: Instant::now(),
            speed: self.anchor.speed,
        };
    }

    /// Folds one server message into the state and says what to do about it.
    fn on_event(&mut self, ev: &Value) -> Action {
        let kind = ev.get("type").and_then(Value::as_str).unwrap_or_default();
        match kind {
            "auth_state" => {
                self.logged_in = ev["logged_in"].as_bool().unwrap_or(false);
                self.is_active = ev["is_active"].as_bool().unwrap_or(false);
            }
            "device_changed" => self.is_active = ev["is_active"].as_bool().unwrap_or(false),
            "playback_state" => {
                // A full snapshot only arrives once logged in.
                self.logged_in = true;
                if let Some(s) = ev["status"].as_str() {
                    self.set_status(s);
                }
                if let Some(uri) = event_uri(ev) {
                    self.uri = Some(uri);
                }
                self.is_active = ev["is_active"].as_bool().unwrap_or(self.is_active);
                if let Some(a) = event_position(ev) {
                    self.sync(a);
                }
            }
            "track_changed" => {
                if let Some(uri) = event_uri(ev) {
                    self.uri = Some(uri);
                }
                // The status is still the previous track's: a load hasn't started until Soloist
                // says it's playing this one (it may yet fail while buffering).
                if self.want.is_some() && !self.started {
                    return Action::None;
                }
            }
            "queue_changed" => {
                self.queue = queue_tracks(ev);
                return Action::None;
            }
            "playback_changed" => {
                if let Some(s) = ev["status"].as_str() {
                    self.set_status(s);
                }
            }
            "position_sync" => {
                if let Some(a) = event_position(ev) {
                    self.sync(a);
                }
            }
            "error" => {
                let message = ev["message"].as_str().unwrap_or("unknown error");
                if self.target.is_some() && !self.started {
                    return Action::Fail(format!("Spotify Soloist: {message}"));
                }
                tracing::warn!("soloist: {message}");
                if message.starts_with("seek failed") {
                    return self.seek_refused();
                }
                return Action::None;
            }
            _ => return Action::None,
        }
        self.check_track()
    }

    /// Takes a position Soloist reported.
    fn sync(&mut self, anchor: Anchor) {
        self.anchor = anchor;
        if self
            .start_seek
            .is_some_and(|(ms, _)| anchor.secs + 1.0 >= f64::from(ms) / 1000.0)
        {
            self.start_seek = None;
        }
    }

    /// Retries a refused start seek. Out of retries, the feed follows Soloist from where it is,
    /// so the deck doesn't sit loading until the track gets to the wanted position.
    fn seek_refused(&mut self) -> Action {
        match self.start_seek {
            Some((ms, left)) if left > 0 => {
                self.start_seek = Some((ms, left - 1));
                Action::RetrySeek(ms)
            }
            Some(_) => {
                self.start_seek = None;
                self.fed = self.position();
                Action::None
            }
            None => Action::None,
        }
    }

    fn check_track(&mut self) -> Action {
        let Some(want) = self.want.clone() else {
            return match &self.follow {
                Some((from, _)) if self.playing() && self.successor_of(from).is_some() => {
                    Action::Follow
                }
                _ => Action::None,
            };
        };
        let ours = self.uri.as_deref() == Some(want.as_str());
        if !self.started {
            if ours && self.playing() {
                self.started = true;
                if self.start_ms > 0 {
                    self.start_seek = Some((self.start_ms, SEEK_RETRIES));
                    return Action::Seek(self.start_ms);
                }
            }
            return Action::None;
        }
        if !ours || self.status == "idle" {
            return Action::Finish;
        }
        Action::None
    }

    /// Starts tracking a new load; returns its generation. A track Soloist is already playing
    /// (it moved on to it by itself) is adopted where it is instead of restarted.
    fn begin(&mut self, uri: &str, start_ms: u32, target: Target) -> u64 {
        self.gen += 1;
        self.follow = None;
        self.want = Some(uri.to_string());
        self.target = Some(target);
        let adopted = self.uri.as_deref() == Some(uri) && self.playing() && start_ms == 0;
        self.started = adopted;
        self.start_ms = start_ms;
        self.start_seek = None;
        self.fed = if adopted {
            self.position()
        } else {
            f64::from(start_ms) / 1000.0
        };
        self.gen
    }

    /// The track Soloist is on, if it's a different one than `from`.
    fn successor_of(&self, from: &str) -> Option<String> {
        self.uri
            .clone()
            .filter(|u| u != from && u.starts_with("spotify:track:"))
    }

    /// Our track finished: hands back its target and the track Soloist moved on to, if it's
    /// already on one (whatever its status: it may still be buffering). Otherwise remembers to
    /// report the next track that plays.
    fn finish(&mut self) -> Option<(Target, Option<String>)> {
        let from = self.want.clone()?;
        let target = self.clear()?;
        let moved = (self.status != "idle")
            .then(|| self.successor_of(&from))
            .flatten();
        if moved.is_none() {
            self.follow = Some((from, Arc::clone(&target.moved)));
        }
        Some((target, moved))
    }

    fn clear(&mut self) -> Option<Target> {
        self.gen += 1;
        self.want = None;
        self.started = false;
        self.start_seek = None;
        self.target.take()
    }

    /// Whether the silent feed may advance: our track is playing and the feed isn't ahead.
    fn may_feed(&self, gen: u64) -> bool {
        gen == self.gen
            && self.started
            && self.playing()
            && self.uri == self.want
            && self.fed < self.position() + LEAD_SECS
    }
}

struct Shared {
    tracker: Mutex<Tracker>,
    commands: mpsc::UnboundedSender<Value>,
}

/// A running Soloist daemon. Dropping the last clone doesn't stop it; the process task owns the
/// child and kills it when the runtime shuts down.
#[derive(Clone)]
pub struct Soloist {
    shared: Arc<Shared>,
    kill: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
}

fn volume_percent(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 100.0).round() as u8
}

fn command(name: &str) -> Value {
    json!({ "type": "command", "command": name })
}

impl Soloist {
    fn with<R>(&self, f: impl FnOnce(&mut Tracker) -> R) -> Option<R> {
        self.shared.tracker.lock().ok().map(|mut t| f(&mut t))
    }

    fn send(&self, v: Value) {
        let _ = self.shared.commands.send(v);
    }

    pub fn alive(&self) -> bool {
        self.with(|t| t.alive).unwrap_or(false)
    }

    pub fn paired(&self) -> bool {
        self.with(|t| t.logged_in).unwrap_or(false)
    }

    pub fn load(&self, uri: &str, position_ms: u32, target: Target) -> Result<()> {
        let (alive, paired, active) = self
            .with(|t| (t.alive, t.logged_in, t.is_active))
            .ok_or_else(|| anyhow!(STOPPED))?;
        if !alive {
            bail!(STOPPED);
        }
        if !paired {
            bail!(NOT_PAIRED);
        }
        let (gen, adopted) = self
            .with(|t| {
                let gen = t.begin(uri, position_ms, target);
                (gen, t.started)
            })
            .ok_or_else(|| anyhow!(STOPPED))?;
        if !active {
            self.send(command("activate"));
        }
        if let Some(v) = self.with(|t| t.volume).flatten() {
            self.send_volume(v);
        }
        if !adopted {
            let mut play = command("play");
            play["uri"] = json!(uri);
            self.send(play);
        }
        self.spawn_feeder(gen);
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(LOAD_TIMEOUT).await;
            let stuck = me
                .with(|t| (t.gen == gen && !t.started).then(|| t.clear()).flatten())
                .flatten();
            if let Some(target) = stuck {
                (target.fail)("Spotify Soloist didn't start this track".into());
            }
        });
        Ok(())
    }

    /// Feeds the deck silence at Soloist's pace on a plain thread, since writes block.
    fn spawn_feeder(&self, gen: u64) {
        let me = self.clone();
        std::thread::spawn(move || {
            let chunk_secs = CHUNK_FRAMES as f64 / RATE;
            enum Step {
                Stop,
                Wait,
                Write(Target),
            }
            loop {
                let step = me
                    .with(|t| {
                        if t.gen != gen {
                            Step::Stop
                        } else if t.may_feed(gen) {
                            t.fed += chunk_secs;
                            t.target.clone().map_or(Step::Stop, Step::Write)
                        } else {
                            Step::Wait
                        }
                    })
                    .unwrap_or(Step::Stop);
                match step {
                    Step::Stop => return,
                    Step::Wait => std::thread::sleep(Duration::from_millis(15)),
                    Step::Write(target) => {
                        // A refused write (deck paused or gone for 2 s) is retried until the
                        // generation moves on.
                        if !(target.write)(vec![0.0; CHUNK_FRAMES * 2]) {
                            me.with(|t| {
                                if t.gen == gen {
                                    t.fed -= chunk_secs;
                                }
                            });
                        }
                    }
                }
            }
        });
    }

    pub fn pause(&self) {
        self.send(command("pause"));
    }

    /// Soloist plays to the system itself, so the deck's volume never reaches it: `v` is 0..1.
    pub fn set_volume(&self, v: f64) {
        let v = volume_percent(v);
        let changed = self
            .with(|t| t.volume.replace(v) != Some(v))
            .unwrap_or(false);
        if changed {
            self.send_volume(v);
        }
    }

    fn send_volume(&self, v: u8) {
        let mut cmd = command("set_volume");
        cmd["volume"] = json!(v);
        self.send(cmd);
    }

    /// Asks for Soloist's up-next list; it arrives as `queue_changed` (see `queue`).
    pub fn request_queue(&self) {
        self.with(|t| t.queue_asked = Some(Instant::now()));
        let mut cmd = command("get_queue");
        cmd["limit"] = json!(30);
        self.send(cmd);
    }

    /// Soloist's up-next list as last reported, and the track it's on. Soloist announces changes
    /// by itself; this also asks again every few seconds in case one was missed.
    pub fn queue(&self) -> (Option<String>, Vec<Track>) {
        let stale = self
            .with(|t| t.queue_asked.is_none_or(|at| at.elapsed() >= QUEUE_REFRESH))
            .unwrap_or(false);
        if stale {
            self.request_queue();
        }
        self.with(|t| (t.uri.clone(), t.queue.clone()))
            .unwrap_or_default()
    }

    /// Skips to Soloist's own next track (its queue or autoplay).
    pub fn skip_next(&self) {
        self.send(command("skip_next"));
    }

    pub fn resume(&self) {
        self.send(command("play"));
    }

    pub fn seek(&self, position_ms: u32) {
        self.with(|t| {
            t.start_seek = None;
            t.fed = f64::from(position_ms) / 1000.0;
            t.anchor = Anchor {
                secs: t.fed,
                at: Instant::now(),
                speed: t.anchor.speed,
            };
        });
        self.send_seek(position_ms);
    }

    fn send_seek(&self, position_ms: u32) {
        let mut seek = command("seek");
        seek["position_ms"] = json!(position_ms);
        self.send(seek);
    }

    pub fn stop(&self) {
        self.with(|t| {
            t.follow = None;
            t.clear()
        });
        self.pause();
    }

    pub fn shutdown(&self) {
        if let Some(tx) = self.kill.lock().ok().and_then(|mut k| k.take()) {
            let _ = tx.send(());
        }
    }

    fn handle(&self, ev: &Value) {
        let Some(action) = self.with(|t| t.on_event(ev)) else {
            return;
        };
        match action {
            Action::None => {}
            Action::Seek(ms) => self.send_seek(ms),
            Action::RetrySeek(ms) => {
                let Some(gen) = self.with(|t| t.gen) else {
                    return;
                };
                let me = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(SEEK_RETRY_WAIT).await;
                    // Not if another load or seek has taken over meanwhile.
                    if me.with(|t| t.gen == gen && t.start_seek.is_some()) == Some(true) {
                        me.send_seek(ms);
                    }
                });
            }
            Action::Follow => {
                let follow = self
                    .with(|t| {
                        let (from, moved) = t.follow.take()?;
                        t.successor_of(&from).map(|uri| (uri, moved))
                    })
                    .flatten();
                if let Some((uri, moved)) = follow {
                    moved(uri);
                }
            }
            Action::Finish => {
                let done = self.with(Tracker::finish).flatten();
                if let Some((target, moved)) = done {
                    // Soloist carried on by itself (autoplay, or someone skipped from another
                    // device). It keeps playing; Mosaic either adopts that track or loads the
                    // next one from its own queue, which replaces it.
                    if let Some(uri) = moved {
                        (target.moved)(uri);
                    }
                    (target.finish)();
                }
            }
            Action::Fail(message) => {
                if let Some(target) = self.with(|t| t.clear()).flatten() {
                    (target.fail)(message);
                }
            }
        }
    }

    fn died(&self, message: &str) {
        let target = self
            .with(|t| {
                t.alive = false;
                t.clear()
            })
            .flatten();
        if let Some(target) = target {
            (target.fail)(message.to_string());
        }
    }
}

#[cfg(windows)]
fn system_tool(name: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut cmd = std::process::Command::new(Path::new(&root).join("System32").join(name));
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

/// The program a process id belongs to.
#[cfg(windows)]
fn process_name(pid: &str) -> Option<String> {
    let out = system_tool("tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    // "soloist.exe","1234","Console","1","10,000 K"
    let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let name = line.strip_prefix('"')?.split('"').next()?;
    Some(name.to_string())
}

#[cfg(windows)]
fn end_process(pid: &str) {
    let _ = system_tool("taskkill.exe")
        .args(["/PID", pid, "/F"])
        .output();
}

#[cfg(not(windows))]
fn process_name(pid: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    #[cfg(not(target_os = "linux"))]
    let comm = {
        let out = std::process::Command::new("ps")
            .args(["-p", pid, "-o", "comm="])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    Some(comm.trim().rsplit('/').next()?.to_string())
}

#[cfg(not(windows))]
fn end_process(pid: &str) {
    let _ = std::process::Command::new("kill").arg(pid).status();
}

/// Ends any Soloist left behind by a previous run (it refuses to share a data dir).
fn kill_stale(data_dir: &Path) {
    let Ok(pid) = std::fs::read_to_string(data_dir.join("soloist.pid")) else {
        return;
    };
    let pid = pid.trim();
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    if process_name(pid).as_deref() == Some(EXE) {
        tracing::info!("soloist: stopping a leftover daemon (pid {pid})");
        end_process(pid);
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Saves the key into Soloist's data dir through `setup-api-key` (stdin), so the daemon reads it
/// from there and it never shows up in its command line for other local users to see.
async fn store_api_key(binary: &Path, data_dir: &Path, key: &str) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut child = hidden(&mut Command::new(binary))
        .arg("setup-api-key")
        .arg("--data-dir")
        .arg(data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| anyhow!("Could not start Spotify Soloist: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(format!("{key}\n").as_bytes()).await?;
    }
    let out = tokio::time::timeout(STARTUP_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| anyhow!("Spotify Soloist didn't save the API key in time"))??;
    if out.status.code() == Some(10) {
        bail!(EXPIRED);
    }
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why.trim().trim_start_matches("Error:").trim();
        bail!(
            "Spotify Soloist rejected the API key{}",
            if why.is_empty() {
                String::new()
            } else {
                format!(": {why}")
            }
        );
    }
    Ok(())
}

fn read_trimmed(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl Services {
    fn soloist_dir(&self) -> PathBuf {
        self.inner.dirs.file("soloist-app")
    }

    /// The Soloist to run: the configured one, the one Mosaic downloaded, or an installed one.
    fn soloist_binary(&self, settings: &SoloistSettings) -> Option<PathBuf> {
        let managed = self.soloist_dir().join(EXE);
        if settings.path.trim().is_empty() && is_executable(&managed) {
            return Some(managed);
        }
        find_binary(&settings.path)
    }

    pub fn soloist_installed(&self, settings: &SoloistSettings) -> bool {
        self.soloist_binary(settings).is_some()
    }

    /// Downloads Spotify's current Soloist build into Mosaic's data folder, replacing an earlier
    /// one, and returns the executable. A running Soloist must be stopped first (Windows locks
    /// running programs). Spotify publishes no checksums, so what vouches for the file is HTTPS
    /// to Spotify's own host, without following redirects elsewhere.
    pub async fn soloist_install(&self) -> Result<PathBuf> {
        static INSTALLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _one_at_a_time = INSTALLING.lock().await;
        let file = build_file(std::env::consts::OS, std::env::consts::ARCH)
            .ok_or_else(|| anyhow!("Spotify has no Soloist build for this computer"))?;
        let staging = self.inner.dirs.file("soloist-download");
        let _ = tokio::fs::remove_dir_all(&staging).await;
        let result = self.soloist_fetch(file, &staging).await;
        let _ = tokio::fs::remove_dir_all(&staging).await;
        super::playback::retry_soloist();
        result
    }

    async fn soloist_fetch(&self, file: &str, staging: &Path) -> Result<PathBuf> {
        use tokio::io::AsyncWriteExt;
        let unpacked = staging.join("app");
        tokio::fs::create_dir_all(&unpacked).await?;
        let archive = staging.join(file);
        tracing::info!("soloist: downloading {BUILDS}/{file}");
        let http = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()?;
        let res = http
            .get(format!("{BUILDS}/{file}"))
            .send()
            .await
            .map_err(|e| anyhow!("Could not download Spotify Soloist: {e}"))?;
        if res.status() != reqwest::StatusCode::OK {
            bail!(
                "Could not download Spotify Soloist: Spotify said {}",
                res.status().as_u16()
            );
        }
        let expected = res.content_length();
        let mut out = tokio::fs::File::create(&archive).await?;
        let mut body = res.bytes_stream();
        let mut got = 0u64;
        while let Some(chunk) = body.next().await {
            let chunk = chunk.map_err(|e| anyhow!("Could not download Spotify Soloist: {e}"))?;
            got += chunk.len() as u64;
            if got > MAX_DOWNLOAD {
                bail!("The Spotify Soloist download is far larger than expected");
            }
            out.write_all(&chunk).await?;
        }
        out.flush().await?;
        drop(out);
        if expected.is_some_and(|n| n != got) {
            bail!("The Spotify Soloist download was cut off");
        }
        self.soloist_place(&archive, &unpacked).await
    }

    /// Unpacks a downloaded archive and swaps it in for the installed build.
    async fn soloist_place(&self, archive: &Path, unpacked: &Path) -> Result<PathBuf> {
        unpack(archive, unpacked).await?;
        if !is_executable(&unpacked.join(EXE)) {
            bail!("The Spotify Soloist download has no {EXE} in it");
        }
        let dir = self.soloist_dir();
        if dir.exists() {
            tokio::fs::remove_dir_all(&dir).await.map_err(|e| {
                anyhow!("Could not replace the old Spotify Soloist (is it still running?): {e}")
            })?;
        }
        if let Some(parent) = dir.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::rename(unpacked, &dir).await?;
        Ok(dir.join(EXE))
    }

    /// Spawns Soloist and connects to its WebSocket, downloading it first when it's missing or
    /// Mosaic's copy has expired. Succeeds even when it isn't paired yet, so the daemon stays up
    /// for the user to pick it in a Spotify app.
    pub(crate) async fn start_soloist(&self, settings: &SoloistSettings) -> Result<Soloist> {
        if !settings.configured() {
            bail!("Add your Spotify Soloist API key first");
        }
        let binary = match self.soloist_binary(settings) {
            Some(b) => b,
            None if settings.path.trim().is_empty() => self.soloist_install().await?,
            None => bail!("No executable Spotify Soloist at {}", settings.path.trim()),
        };
        match self.spawn_soloist(&binary, settings).await {
            Err(e) if e.to_string() == EXPIRED && binary.starts_with(self.soloist_dir()) => {
                tracing::info!("soloist: this build expired, getting the current one");
                let binary = self.soloist_install().await?;
                self.spawn_soloist(&binary, settings).await
            }
            other => other,
        }
    }

    async fn spawn_soloist(&self, binary: &Path, settings: &SoloistSettings) -> Result<Soloist> {
        let data_dir = self.inner.dirs.file("soloist");
        let cache_dir = self.inner.dirs.images().with_file_name("soloist");
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
        let dir = data_dir.clone();
        tokio::task::spawn_blocking(move || kill_stale(&dir)).await?;
        let port_file = data_dir.join("ws.port");
        let addr_file = data_dir.join("ws.addr");
        let _ = std::fs::remove_file(&port_file);

        store_api_key(binary, &data_dir, settings.api_key.trim()).await?;

        let mut child = hidden(&mut Command::new(binary))
            .arg("--device-name")
            .arg(DEVICE_NAME)
            .arg("--data-dir")
            .arg(&data_dir)
            .arg("--cache-dir")
            .arg(&cache_dir)
            .arg("--cache-size")
            .arg("1024")
            .arg("--ws")
            .arg("127.0.0.1:0")
            // Until Mosaic's first `set_volume`; Soloist would start at 40.
            .arg("--initial-volume")
            .arg(volume_percent(self.spotify_volume()).to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| anyhow!("Could not start Spotify Soloist: {e}"))?;
        let last_line: Arc<Mutex<String>> = Arc::default();
        let restoring = Arc::new(std::sync::atomic::AtomicBool::new(false));
        for pipe in [
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Send + Unpin>),
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Send + Unpin>),
        ]
        .into_iter()
        .flatten()
        {
            let last = Arc::clone(&last_line);
            let restoring = Arc::clone(&restoring);
            tokio::spawn(async move {
                let mut lines = BufReader::new(pipe).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    tracing::info!("soloist: {line}");
                    if line.contains("restoring session") {
                        restoring.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    if let Ok(mut l) = last.lock() {
                        *l = line;
                    }
                }
            });
        }

        let deadline = Instant::now() + STARTUP_TIMEOUT;
        let port = loop {
            if let Some(status) = child.try_wait()? {
                let last = last_line.lock().map(|l| l.clone()).unwrap_or_default();
                return Err(match status.code() {
                    Some(10) => anyhow!(EXPIRED),
                    code => anyhow!(
                        "Spotify Soloist exited ({}){}",
                        code.map_or("signal".into(), |c| format!("code {c}")),
                        if last.is_empty() {
                            String::new()
                        } else {
                            format!(": {last}")
                        }
                    ),
                });
            }
            if let Some(port) = read_trimmed(&port_file).and_then(|p| p.parse::<u16>().ok()) {
                break port;
            }
            if Instant::now() > deadline {
                bail!("Spotify Soloist started but its control socket never came up");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        let host = read_trimmed(&addr_file).unwrap_or_else(|| "127.0.0.1".into());
        let (ws, _) = tokio_tungstenite::connect_async(format!("ws://{host}:{port}"))
            .await
            .map_err(|e| anyhow!("Could not connect to Spotify Soloist: {e}"))?;
        let (mut sink, mut stream) = ws.split();

        let (commands, mut outbox) = mpsc::unbounded_channel::<Value>();
        let (kill_tx, kill_rx) = tokio::sync::oneshot::channel();
        let soloist = Soloist {
            shared: Arc::new(Shared {
                tracker: Mutex::new(Tracker {
                    volume: Some(volume_percent(self.spotify_volume())),
                    ..Tracker::default()
                }),
                commands,
            }),
            kill: Arc::new(Mutex::new(Some(kill_tx))),
        };

        tokio::spawn(async move {
            while let Some(v) = outbox.recv().await {
                if sink.send(WsMessage::text(v.to_string())).await.is_err() {
                    break;
                }
            }
        });
        let reader = soloist.clone();
        tokio::spawn(async move {
            while let Some(Ok(msg)) = stream.next().await {
                let Ok(text) = msg.to_text() else { continue };
                if let Ok(ev) = serde_json::from_str::<Value>(text) {
                    reader.handle(&ev);
                }
            }
            reader.died(STOPPED);
        });
        // Events can be missed (or arrive in a shape this build doesn't know); a cheap state
        // poll while Mosaic is playing through Soloist keeps the tracker honest.
        let poller = soloist.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                match poller.with(|t| (t.alive, t.target.is_some())) {
                    Some((true, true)) => poller.send(command("get_state")),
                    Some((true, false)) => {}
                    _ => break,
                }
            }
        });
        let watcher = soloist.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                s = child.wait() => s.ok(),
                _ = kill_rx => {
                    let _ = child.kill().await;
                    None
                }
            };
            watcher.died(match status.and_then(|s| s.code()) {
                Some(10) => EXPIRED,
                _ => STOPPED,
            });
        });

        // The server greets with auth_state; give it a moment so `paired()` is meaningful. A
        // paired Soloist says it isn't logged in until it has restored its session.
        let connected = Instant::now();
        while soloist.alive() && !soloist.paired() {
            let wait = if restoring.load(std::sync::atomic::Ordering::Relaxed) {
                RESTORE_TIMEOUT
            } else {
                PAIRED_WAIT
            };
            if connected.elapsed() >= wait {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(soloist)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/spotify/soloist.rs"]
mod tests;
