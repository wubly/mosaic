//! Spotify Connect remote control: the user's other Spotify devices (a phone, a speaker, the
//! desktop app) and what they are playing, through the Web API's `/me/player` endpoints. Mosaic
//! never plays audio here; it shows the device's state and sends it commands, the way Spotify's
//! own apps control each other. Needs the `user-read-playback-state` and
//! `user-modify-playback-state` scopes (asked for since 0.6.2).

use anyhow::{bail, Result};
use mosaic_core::model::Track;
use serde_json::{json, Value};

use super::web_api::{slim, text};
use crate::Services;

/// The name Mosaic's own web player registers with Spotify (see `web/player.html`).
pub const OWN_DEVICE_NAME: &str = "Mosaic";

/// Scopes the remote needs.
const SCOPES: [&str; 2] = ["user-read-playback-state", "user-modify-playback-state"];

pub const NEEDS_SCOPES: &str =
    "Reconnect Spotify in the Spotify tab to control your other devices from Mosaic";

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Spotify's device type: "Smartphone", "Computer", "Speaker", "TV", …
    pub kind: String,
    pub active: bool,
    /// 0–100, when the device lets Spotify set it.
    pub volume: Option<u8>,
    /// A private session or a restricted device takes no commands.
    pub restricted: bool,
}

impl Device {
    fn from_json(v: &Value) -> Option<Device> {
        let id = v["id"].as_str()?.to_string();
        let supports_volume = v["supports_volume"].as_bool().unwrap_or(true);
        Some(Device {
            id,
            name: text(&v["name"]),
            kind: text(&v["type"]),
            active: v["is_active"].as_bool().unwrap_or(false),
            volume: v["volume_percent"]
                .as_u64()
                .filter(|_| supports_volume)
                .map(|n| n.min(100) as u8),
            restricted: v["is_restricted"].as_bool().unwrap_or(false),
        })
    }

    /// Mosaic's own web player, which plays through Mosaic's normal path instead.
    pub fn is_own(&self, own_id: Option<&str>) -> bool {
        own_id == Some(self.id.as_str()) || self.name == OWN_DEVICE_NAME
    }
}

/// Spotify's repeat mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    Context,
    Track,
}

impl Repeat {
    fn parse(s: &str) -> Repeat {
        match s {
            "context" => Repeat::Context,
            "track" => Repeat::Track,
            _ => Repeat::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::Context => "context",
            Repeat::Track => "track",
        }
    }

    /// Off → all → one → off, like Mosaic's own repeat button.
    pub fn next(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::Context,
            Repeat::Context => Repeat::Track,
            Repeat::Track => Repeat::Off,
        }
    }
}

/// What the active device is doing, from `GET /me/player`.
#[derive(Clone, Debug, Default)]
pub struct Playback {
    pub device: Option<Device>,
    pub playing: bool,
    pub progress_ms: u64,
    /// `None` between tracks, or for an episode/ad.
    pub track: Option<Track>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Playback {
    pub fn from_json(v: &Value) -> Playback {
        let item = &v["item"];
        let track = (item.is_object() && item["type"].as_str() != Some("episode"))
            .then(|| slim(item))
            .filter(|t| !t.title.is_empty());
        Playback {
            device: Device::from_json(&v["device"]),
            playing: v["is_playing"].as_bool().unwrap_or(false),
            progress_ms: v["progress_ms"].as_u64().unwrap_or(0),
            track,
            shuffle: v["shuffle_state"].as_bool().unwrap_or(false),
            repeat: Repeat::parse(v["repeat_state"].as_str().unwrap_or("off")),
        }
    }
}

/// A command for the device being controlled.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Resume,
    Pause,
    Next,
    Previous,
    SeekMs(u64),
    /// 0–100.
    Volume(u8),
    Shuffle(bool),
    Repeat(Repeat),
    /// Play these track URIs from `offset`.
    PlayUris {
        uris: Vec<String>,
        offset: usize,
    },
    /// Add a track URI to the device's queue.
    Queue(String),
}

impl Services {
    /// Whether the stored sign-in may read and control the user's devices.
    pub fn spotify_can_control(&self) -> bool {
        self.spotify_granted(&SCOPES)
    }

    /// The account's Spotify Connect devices, as Spotify lists them right now.
    pub async fn spotify_devices(&self) -> Result<Vec<Device>> {
        if !self.spotify_can_control() {
            bail!(NEEDS_SCOPES);
        }
        let json = self.spotify_api("/me/player/devices", &[]).await?;
        Ok(json["devices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Device::from_json)
            .collect())
    }

    /// What the active device is playing; `None` when no device is active.
    pub async fn spotify_player(&self) -> Result<Option<Playback>> {
        if !self.spotify_can_control() {
            bail!(NEEDS_SCOPES);
        }
        let json = self
            .spotify_api("/me/player", &[("additional_types", "track".into())])
            .await?;
        if json.is_null() {
            return Ok(None);
        }
        Ok(Some(Playback::from_json(&json)))
    }

    /// Moves playback to `device` (what was playing carries on there, paused or playing as
    /// `play` says).
    pub async fn spotify_transfer(&self, device: &str, play: bool) -> Result<()> {
        self.spotify_send(
            reqwest::Method::PUT,
            "/me/player",
            &[],
            Some(json!({ "device_ids": [device], "play": play })),
        )
        .await
        .map(drop)
    }

    /// Sends `command` to `device`.
    pub async fn spotify_command(&self, device: &str, command: Command) -> Result<()> {
        use reqwest::Method;
        let id = ("device_id", device.to_string());
        let (method, path, query, body) = match command {
            Command::Resume => (Method::PUT, "/me/player/play", vec![id], None),
            Command::Pause => (Method::PUT, "/me/player/pause", vec![id], None),
            Command::Next => (Method::POST, "/me/player/next", vec![id], None),
            Command::Previous => (Method::POST, "/me/player/previous", vec![id], None),
            Command::SeekMs(ms) => (
                Method::PUT,
                "/me/player/seek",
                vec![id, ("position_ms", ms.to_string())],
                None,
            ),
            Command::Volume(v) => (
                Method::PUT,
                "/me/player/volume",
                vec![id, ("volume_percent", v.min(100).to_string())],
                None,
            ),
            Command::Shuffle(on) => (
                Method::PUT,
                "/me/player/shuffle",
                vec![id, ("state", on.to_string())],
                None,
            ),
            Command::Repeat(r) => (
                Method::PUT,
                "/me/player/repeat",
                vec![id, ("state", r.as_str().to_string())],
                None,
            ),
            Command::PlayUris { uris, offset } => (
                Method::PUT,
                "/me/player/play",
                vec![id],
                Some(json!({ "uris": uris, "offset": { "position": offset } })),
            ),
            Command::Queue(uri) => (
                Method::POST,
                "/me/player/queue",
                vec![id, ("uri", uri)],
                None,
            ),
        };
        let query: Vec<(&str, String)> = query;
        self.spotify_send(method, path, &query, body)
            .await
            .map(drop)
    }
}

/// The Spotify URIs of `list` around `index` that a remote device can play (at most `MAX`,
/// Spotify's limit for one play request), and where `index` landed among them. `None` when
/// the track at `index` isn't a Spotify track.
pub fn playable_window(list: &[Track], index: usize) -> Option<(Vec<String>, usize)> {
    const MAX: usize = 100;
    let uri = |t: &Track| {
        (t.source == mosaic_core::model::Source::Spotify)
            .then(|| t.uri.clone())
            .flatten()
            .filter(|u| u.starts_with("spotify:track:"))
    };
    uri(list.get(index)?)?;
    let start = index.saturating_sub(MAX / 4);
    let mut uris = Vec::new();
    let mut offset = 0;
    for (i, t) in list.iter().enumerate().skip(start) {
        if uris.len() >= MAX {
            break;
        }
        if let Some(u) = uri(t) {
            if i == index {
                offset = uris.len();
            }
            uris.push(u);
        }
    }
    Some((uris, offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(id: &str) -> Track {
        serde_json::from_value(json!({
            "id": format!("sp:{id}"),
            "source": "spotify",
            "uri": format!("spotify:track:{id}"),
            "title": id,
            "artist": "a",
        }))
        .unwrap()
    }

    fn sc(id: &str) -> Track {
        serde_json::from_value(json!({
            "id": format!("sc:{id}"),
            "source": "soundcloud",
            "title": id,
            "artist": "a",
        }))
        .unwrap()
    }

    #[test]
    fn parses_player_state() {
        let v = json!({
            "device": { "id": "d1", "name": "Pixel", "type": "Smartphone", "is_active": true,
                        "volume_percent": 40, "supports_volume": true, "is_restricted": false },
            "is_playing": true,
            "progress_ms": 61000,
            "shuffle_state": true,
            "repeat_state": "track",
            "item": { "type": "track", "id": "t1", "uri": "spotify:track:t1", "name": "Song",
                      "duration_ms": 200000, "artists": [{ "name": "Band", "id": "a1" }],
                      "album": { "name": "LP", "id": "al1", "images": [] } }
        });
        let p = Playback::from_json(&v);
        let d = p.device.unwrap();
        assert_eq!(
            (d.name.as_str(), d.volume, d.active),
            ("Pixel", Some(40), true)
        );
        assert!(p.playing && p.shuffle);
        assert_eq!(p.repeat, Repeat::Track);
        assert_eq!(p.progress_ms, 61000);
        let t = p.track.unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("Song", "Band"));
    }

    #[test]
    fn no_volume_when_unsupported() {
        let d = Device::from_json(&json!({ "id": "x", "name": "TV", "type": "TV",
            "volume_percent": 100, "supports_volume": false }))
        .unwrap();
        assert_eq!(d.volume, None);
    }

    #[test]
    fn episodes_have_no_track() {
        let v = json!({ "is_playing": true, "item": { "type": "episode", "name": "Pod" } });
        assert!(Playback::from_json(&v).track.is_none());
    }

    #[test]
    fn window_skips_other_services_and_finds_offset() {
        let list = vec![sp("a"), sc("b"), sp("c"), sp("d")];
        let (uris, offset) = playable_window(&list, 2).unwrap();
        assert_eq!(
            uris,
            ["spotify:track:a", "spotify:track:c", "spotify:track:d"]
        );
        assert_eq!(offset, 1);
        assert!(playable_window(&list, 1).is_none());
    }

    #[test]
    fn window_caps_at_one_hundred() {
        let list: Vec<Track> = (0..300).map(|i| sp(&i.to_string())).collect();
        let (uris, offset) = playable_window(&list, 200).unwrap();
        assert_eq!(uris.len(), 100);
        assert_eq!(uris[offset], "spotify:track:200");
    }

    #[test]
    fn repeat_cycles() {
        assert_eq!(Repeat::Off.next(), Repeat::Context);
        assert_eq!(Repeat::Context.next(), Repeat::Track);
        assert_eq!(Repeat::Track.next(), Repeat::Off);
    }
}
