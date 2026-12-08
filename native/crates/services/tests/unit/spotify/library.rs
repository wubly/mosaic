use super::*;

#[test]
fn playlist_cards_map_owner_and_strip_html() {
    let c = playlist_card(&json!({
        "id": "p", "name": "Mix", "collaborative": false,
        "owner": {"id": "u1", "display_name": "Me"},
        "images": [{"url": "big"}],
        "description": "Fresh <a href=\"x\">picks</a> &amp; more",
        "tracks": {"total": 42}
    }));
    assert_eq!((c.owner.as_str(), c.owner_id.as_str()), ("Me", "u1"));
    assert_eq!(c.description, "Fresh picks & more");
    assert_eq!((c.total, c.image.as_str()), (42, "big"));
    let newer = playlist_card(&json!({"id": "p", "owner": {"id": "u"}, "items": {"total": 3}}));
    assert_eq!((newer.total, newer.owner.as_str()), (3, "u"));
}

#[test]
fn track_ids_lose_the_mosaic_prefix() {
    assert_eq!(bare_id("sp:abc"), "abc");
    assert_eq!(bare_id("abc"), "abc");
}
