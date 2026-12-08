use super::*;
use serde_json::json;

#[test]
fn users_become_artist_cards() {
    let u = json!({"id": 7, "username": "Daft Punk", "followers_count": 1_260_000,
                   "avatar_url": "https://i1.sndcdn.com/avatars-x-large.jpg"});
    let c = user_card(&u).unwrap();
    assert_eq!((c.kind, c.id.as_str()), (CardKind::Artist, "7"));
    assert_eq!(c.subtitle, "1.3M followers");
    assert_eq!(c.image, "https://i1.sndcdn.com/avatars-x-t300x300.jpg");
    assert!(user_card(&json!({"id": 1})).is_none());
}

#[test]
fn sets_are_albums_or_playlists() {
    let album = json!({"id": 1, "title": "Homework", "is_album": true, "set_type": "album",
                       "release_date": "1997-01-20T00:00:00Z",
                       "user": {"username": "Daft Punk"}, "artwork_url": null,
                       "tracks": [{"id": 5, "artwork_url": "https://i1.sndcdn.com/a-large.jpg"}]});
    let c = set_card(&album).unwrap();
    assert_eq!(c.kind, CardKind::Album);
    assert_eq!(c.subtitle, "1997 · Daft Punk");
    assert_eq!(c.image, "https://i1.sndcdn.com/a-t300x300.jpg");
    let ep = json!({"id": 2, "title": "E", "is_album": true, "set_type": "ep",
                    "published_at": "2020-05-01", "user": {"username": "X"}});
    assert_eq!(set_card(&ep).unwrap().subtitle, "2020 · EP");
    let list = json!({"id": 3, "title": "Mix", "is_album": false, "user": {"username": "dj"}});
    let c = set_card(&list).unwrap();
    assert_eq!((c.kind, c.subtitle.as_str()), (CardKind::Playlist, "dj"));
}

#[test]
fn only_bare_set_tracks_are_looked_up() {
    let set = json!({"tracks": [
        {"id": 1, "title": "Full"}, {"id": 2, "kind": "track"}, {"id": 3}
    ]});
    assert_eq!(missing_ids(&set), [2, 3]);
}
