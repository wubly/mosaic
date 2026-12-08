use mosaic_core::model::{Source, Track, TrackId};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    Mp3,
    Aac,
    Opus,
}

#[derive(Clone, Debug)]
pub struct Transcoding {
    pub url: String,
    pub hls: bool,
    pub codec: Codec,
}

fn codec_of(mime: &str) -> Codec {
    if mime.contains("opus") || mime.contains("ogg") {
        Codec::Opus
    } else if mime.contains("mp4") || mime.contains("aac") {
        Codec::Aac
    } else {
        Codec::Mp3
    }
}

fn rank(t: &Transcoding) -> u8 {
    match (t.hls, t.codec) {
        (false, _) => 0,
        (true, Codec::Mp3) => 1,
        (true, Codec::Aac) => 2,
        (true, Codec::Opus) => 3,
    }
}

/// Full (non-snipped) streams, best first: progressive, then HLS mp3, aac, opus.
pub fn full_streams(transcodings: Option<&Value>) -> Vec<Transcoding> {
    let mut out: Vec<Transcoding> = transcodings
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| !t["snipped"].as_bool().unwrap_or(false))
        .filter_map(|t| {
            let protocol = t["format"]["protocol"].as_str()?;
            if protocol != "hls" && protocol != "progressive" {
                return None;
            }
            Some(Transcoding {
                url: t["url"].as_str()?.to_string(),
                hls: protocol == "hls",
                codec: codec_of(t["format"]["mime_type"].as_str().unwrap_or("")),
            })
        })
        .collect();
    out.sort_by_key(rank);
    out
}

pub fn slim_track(t: &Value) -> Option<Track> {
    let id = t["id"].as_u64()?;
    let art = t["artwork_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| t["user"]["avatar_url"].as_str())
        .unwrap_or("");
    let streamable = t["streamable"] != Value::Bool(false)
        && t["policy"].as_str() != Some("BLOCK")
        && !full_streams(t["media"].get("transcodings")).is_empty();

    Some(Track {
        id: TrackId::Num(id),
        source: Source::SoundCloud,
        title: t["title"].as_str()?.to_string(),
        artist: t["user"]["username"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string(),
        album: String::new(),
        artwork: art.replacen("-large", "-t500x500", 1),
        thumb: art.replacen("-large", "-t300x300", 1),
        duration: t["duration"].as_u64().unwrap_or(0),
        permalink: t["permalink_url"].as_str().map(str::to_string),
        streamable,
        folder: None,
        lrc_path: None,
        uri: None,
        // The uploader stands in for the artist (see `catalog`).
        artist_id: t["user"]["id"].as_u64().map(|id| id.to_string()),
        album_id: None,
        video_id: None,
        extra: Default::default(),
    })
}

pub fn playable(list: Option<&Value>) -> Vec<Track> {
    playable_with_signals(list).0
}

/// `playable`, plus how many plays each track has and whether its uploader is verified, for
/// ranking search results.
pub fn playable_with_signals(list: Option<&Value>) -> (Vec<Track>, Vec<u64>, Vec<bool>) {
    let mut tracks = Vec::new();
    let mut plays = Vec::new();
    let mut verified = Vec::new();
    for t in list.and_then(Value::as_array).into_iter().flatten() {
        if !(t["id"].as_u64().is_some_and(|id| id != 0)
            && t["title"].as_str().is_some_and(|s| !s.is_empty()))
        {
            continue;
        }
        let Some(track) = slim_track(t).filter(|t| t.streamable) else {
            continue;
        };
        tracks.push(track);
        plays.push(t["playback_count"].as_u64().unwrap_or(0));
        verified.push(t["user"]["verified"].as_bool().unwrap_or(false));
    }
    (tracks, plays, verified)
}

#[cfg(test)]
#[path = "../../tests/unit/soundcloud/tracks.rs"]
mod tests;
