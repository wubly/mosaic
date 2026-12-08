use std::sync::LazyLock;

use regex::Regex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Playlist,
    Album,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Playlist => "playlist",
            Kind::Album => "album",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpotifyRef {
    pub kind: Kind,
    pub id: String,
}

static WEB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"open\.spotify\.com/(?:intl-[a-z-]+/)?(playlist|album)/([A-Za-z0-9]+)")
        .expect("static regex")
});
static URI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"spotify:(playlist|album):([A-Za-z0-9]+)").expect("static regex"));

pub fn parse_spotify_url(input: &str) -> Option<SpotifyRef> {
    let caps = WEB.captures(input).or_else(|| URI.captures(input))?;
    Some(SpotifyRef {
        kind: if &caps[1] == "playlist" {
            Kind::Playlist
        } else {
            Kind::Album
        },
        id: caps[2].to_string(),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/spotify/url.rs"]
mod tests;
