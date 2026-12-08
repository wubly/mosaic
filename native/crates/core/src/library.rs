use chrono::NaiveDate;
use rand::random_range;

use crate::model::{HistoryEntry, PlayStat, Playlist, Session, Store, Track, TrackId};
use crate::stats::day_key;

const HISTORY_CAP: usize = 100;

fn new_playlist_id() -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    (0..8)
        .map(|_| CHARS[random_range(0..CHARS.len())] as char)
        .collect()
}

impl Store {
    pub fn save_session(&mut self, patch: Session) {
        self.session
            .get_or_insert_with(Session::default)
            .merge(patch);
    }

    pub fn is_liked(&self, id: &TrackId) -> bool {
        self.likes.iter().any(|t| &t.id == id)
    }

    /// Returns the new liked state.
    pub fn toggle_like(&mut self, track: &Track) -> bool {
        if self.is_liked(&track.id) {
            self.likes.retain(|t| t.id != track.id);
            false
        } else {
            self.likes.insert(0, track.strip());
            true
        }
    }

    pub fn create_playlist(&mut self, name: &str, tracks: &[Track]) -> String {
        let id = new_playlist_id();
        let name = name.trim();
        self.playlists.push(Playlist {
            id: id.clone(),
            name: if name.is_empty() {
                "Untitled playlist".into()
            } else {
                name.into()
            },
            tracks: tracks.iter().map(Track::strip).collect(),
            extra: Default::default(),
        });
        id
    }

    pub fn rename_playlist(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) {
            p.name = name.into();
        }
    }

    pub fn delete_playlist(&mut self, id: &str) {
        self.playlists.retain(|p| p.id != id);
    }

    /// Returns `false` when the playlist is missing or already has the track.
    pub fn add_to_playlist(&mut self, id: &str, track: &Track) -> bool {
        match self.playlists.iter_mut().find(|p| p.id == id) {
            Some(p) if !p.tracks.iter().any(|t| t.id == track.id) => {
                p.tracks.push(track.strip());
                true
            }
            _ => false,
        }
    }

    pub fn remove_from_playlist(&mut self, id: &str, track_id: &TrackId) {
        if let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) {
            p.tracks.retain(|t| &t.id != track_id);
        }
    }

    pub fn reorder_playlist(&mut self, id: &str, tracks: Vec<Track>) {
        if let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) {
            p.tracks = tracks;
        }
    }

    pub fn record_play(&mut self, track: &Track, at_ms: i64) {
        let stripped = track.strip();
        if self.history.first().is_some_and(|h| h.track.id == track.id) {
            self.history.remove(0);
        }
        self.history.insert(
            0,
            HistoryEntry {
                track: stripped.clone(),
                at: at_ms,
            },
        );
        self.history.truncate(HISTORY_CAP);

        let key = track.id.key();
        let seconds = self.plays.get(&key).map_or(0.0, |p| p.seconds);
        let count = self.plays.get(&key).map_or(0, |p| p.count);
        self.plays.insert(
            key,
            PlayStat {
                track: stripped,
                count: count + 1,
                seconds,
            },
        );
    }

    pub fn add_seconds(&mut self, track: &Track, secs: f64, today: NaiveDate) {
        let stat = self
            .plays
            .entry(track.id.key())
            .or_insert_with(|| PlayStat {
                track: track.strip(),
                count: 0,
                seconds: 0.0,
            });
        stat.seconds += secs;
        *self.days.entry(day_key(today)).or_insert(0.0) += secs;
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.plays.clear();
        self.days.clear();
    }

    pub fn add_sources(&mut self, paths: &[String]) {
        for p in paths {
            if !self.sources.contains(p) {
                self.sources.push(p.clone());
            }
        }
    }

    pub fn remove_source(&mut self, path: &str) {
        self.sources.retain(|s| s != path);
    }
}

#[cfg(test)]
#[path = "../tests/unit/library.rs"]
mod tests;
