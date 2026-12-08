use super::*;
use serde_json::json;

#[test]
fn search_hits_become_tracks() {
    let hit = json!({
        "id": "155102871061270528", "trackId": "155102871061270528",
        "title": "One More Time", "artistIds": ["153542153123926016"],
        "artistNames": ["Daft Punk"], "releaseId": "155102851176075264",
        "artwork": "https://tracks.monochrome.st/proxy/mi/155102851176075264-1A01.jpg",
        "explicit": false, "playable": true, "duration": 320357,
        "isrc": "GBDUW0000053", "recordingId": "156636455916015616"
    });
    let t = slim_track(&hit).unwrap();
    assert_eq!(t.id.key(), "mono:155102871061270528");
    assert_eq!(t.source, Source::Monochrome);
    assert_eq!(t.artist, "Daft Punk");
    assert_eq!(t.duration, 320357);
    assert_eq!(t.album_id.as_deref(), Some("155102851176075264"));
    assert_eq!(
        stream_url(&t.id),
        "https://tracks.monochrome.st/track/155102871061270528"
    );
}

#[test]
fn release_tracks_use_artist_objects_and_skip_unplayable() {
    let list = json!([
        {"trackId": "1", "title": "A", "duration": 200000, "playable": true,
         "artists": [{"artistId": "9", "name": "daftpunk", "displayName": "Daft Punk"}]},
        {"trackId": "2", "title": "B", "duration": 200000, "playable": false}
    ]);
    let tracks = slim_all(&list);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].artist, "Daft Punk");
    assert_eq!(tracks[0].artist_id.as_deref(), Some("9"));
}
