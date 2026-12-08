//! Port of `importPlaylist` in `electron/spotify/ipc.js`, minus the browser scrape.

use anyhow::Result;

use super::embed::Imported;
use super::url::{parse_spotify_url, Kind};
use crate::Services;

pub const EMBED_LIMIT: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Imported(Imported),
    BadUrl,
    Unavailable,
}

/// Picks between the embed result (≤100 tracks) and the full API list.
pub fn choose(embed: Option<Imported>, api: Option<Result<Imported, ()>>) -> Option<Imported> {
    match (embed, api) {
        (Some(e), _) if e.tracks.len() < EMBED_LIMIT => Some(e),
        (Some(e), Some(Ok(a))) if a.tracks.len() > e.tracks.len() => Some(Imported {
            cover: if e.cover.is_empty() { a.cover } else { e.cover },
            owner: if e.owner.is_empty() { a.owner } else { e.owner },
            ..a
        }),
        (Some(e), _) => Some(e),
        (None, Some(Ok(a))) if !a.tracks.is_empty() => Some(a),
        _ => None,
    }
}

impl Services {
    pub async fn spotify_import(&self, input: &str) -> Outcome {
        let Some(r) = parse_spotify_url(input) else {
            return Outcome::BadUrl;
        };
        let embed = self.spotify_embed(&r).await;
        let need_api = embed.as_ref().is_none_or(|e| e.tracks.len() >= EMBED_LIMIT);
        let api = if need_api && self.spotify_status().await.connected {
            Some(
                match r.kind {
                    Kind::Playlist => self.spotify_playlist_tracks(&r.id).await,
                    Kind::Album => self.spotify_album_tracks(&r.id).await,
                }
                .map_err(|_| ()),
            )
        } else {
            None
        };
        match choose(embed, api) {
            Some(i) => Outcome::Imported(i),
            None => Outcome::Unavailable,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/spotify/import.rs"]
mod tests;
