use super::*;

fn t(id: u64, title: &str, artist: &str, album: &str, folder: &str, dur: u64) -> Track {
    serde_json::from_value(serde_json::json!({
        "id": format!("local:{id}"), "source": "local", "title": title, "artist": artist,
        "album": album, "folder": folder, "duration": dur,
    }))
    .unwrap()
}

fn lib() -> Vec<Track> {
    vec![
        t(1, "Zebra", "Beta", "B1", "/m/b", 100),
        t(2, "Alpha", "alpha", "A1", "/m/a", 300),
        t(3, "Apple", "Alpha", "A1", "/m/a", 200),
        t(4, "Mystery", UNKNOWN, "", "/m/x", 50),
        t(5, "Élan", "Alpha", "A0", "/m/a", 10),
    ]
}

#[test]
fn artist_sort_is_accent_and_case_insensitive_with_unknown_last() {
    let (tracks, rows) = build(&lib(), "", Sort::Artist);
    let titles: Vec<_> = tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, ["Élan", "Alpha", "Apple", "Zebra", "Mystery"]);
    let headers: Vec<_> = rows
        .iter()
        .filter_map(|r| match r {
            Row::Header { name, tracks } => Some((name.as_str(), tracks.len())),
            _ => None,
        })
        .collect();
    assert_eq!(
        headers,
        [
            ("Alpha", 1),
            ("alpha", 1),
            ("Alpha", 1),
            ("Beta", 1),
            (UNKNOWN, 1)
        ]
    );
}

#[test]
fn filter_matches_across_fields() {
    let (tracks, _) = build(&lib(), "/m/x", Sort::Title);
    assert_eq!(tracks.len(), 1);
    let (tracks, rows) = build(&lib(), "alpha", Sort::Title);
    assert_eq!(tracks.len(), 3);
    assert_eq!(rows.len(), 3, "title sort has no headers");
}

#[test]
fn length_sorts_longest_first_and_folder_groups() {
    let (tracks, _) = build(&lib(), "", Sort::Length);
    assert_eq!(tracks[0].title, "Alpha");
    let (_, rows) = build(&lib(), "", Sort::Folder);
    let headers = rows
        .iter()
        .filter(|r| matches!(r, Row::Header { .. }))
        .count();
    assert_eq!(headers, 3);
}

#[test]
fn base_takes_the_last_path_component() {
    assert_eq!(base("/home/u/Music/"), "Music");
    assert_eq!(base("C:\\Users\\u\\Music"), "Music");
}
