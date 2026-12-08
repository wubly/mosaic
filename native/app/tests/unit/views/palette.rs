use super::*;

fn t(id: u64, title: &str, artist: &str) -> Track {
    serde_json::from_value(
        serde_json::json!({"id": id, "source": "local", "title": title, "artist": artist}),
    )
    .unwrap()
}

#[test]
fn empty_query_lists_actions_only() {
    let items = build_items("", &[t(1, "Song", "A")], actions(false));
    assert_eq!(items.len(), 10);
    assert!(items.iter().all(|i| matches!(i, Item::Action(..))));
}

#[test]
fn tracks_come_first_deduped_and_a_search_entry_ends_the_list() {
    let tracks = [
        t(1, "Midnight City", "M83"),
        t(1, "Midnight City", "M83"),
        t(2, "City Lights", "X"),
    ];
    let items = build_items("city", &tracks, actions(false));
    assert!(matches!(&items[0], Item::Track(x) if x.id.key() == "1"));
    assert!(matches!(&items[1], Item::Track(x) if x.id.key() == "2"));
    assert!(matches!(items.last(), Some(Item::Search(q)) if q == "city"));
    assert_eq!(
        items.iter().filter(|i| matches!(i, Item::Track(_))).count(),
        2
    );
}

#[test]
fn one_character_queries_skip_track_search() {
    let items = build_items("m", &[t(1, "Midnight", "M83")], actions(false));
    assert!(items.iter().all(|i| !matches!(i, Item::Track(_))));
}

#[test]
fn eq_label_follows_state() {
    assert!(actions(true)
        .iter()
        .any(|(_, l, _)| l == "Turn equalizer off"));
    assert!(actions(false)
        .iter()
        .any(|(_, l, _)| l == "Turn equalizer on"));
}
