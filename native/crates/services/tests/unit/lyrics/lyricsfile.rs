use super::*;

const FILE: &str = r#"version: '1.0'
metadata:
  title: Song
  duration_ms: 200000
lines:
- text: I've been tryna call
  start_ms: 27100
  end_ms: 28198
  words:
  - text: 'I''ve '
    start_ms: 27139
  - text: "been "
    start_ms: 27528
    end_ms: 27700
  - text: 'try'
    start_ms: 27819
  - text: 'na '
    start_ms: 27950
  - text: call
    start_ms: 28130
- text: No words here
  start_ms: 30000
- text: Not the same
  start_ms: 32000
  words:
  - text: other
    start_ms: 32000
- text: ''
  start_ms: 33000
plain: |-
  I've been tryna call
"#;

#[test]
fn words_come_with_their_own_times() {
    let lines = parse_lyricsfile(FILE).unwrap();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        (lines[0].t, lines[0].text.as_str()),
        (27.1, "I've been tryna call")
    );
    let words = lines[0].words.as_ref().unwrap();
    let texts: Vec<_> = words.iter().map(|w| (w.w.as_str(), w.gap)).collect();
    assert_eq!(
        texts,
        [
            ("I've", true),
            ("been", true),
            ("tryna", true),
            ("call", false)
        ]
    );
    assert_eq!((words[1].t, words[1].end), (27.528, Some(27.7)));
    assert_eq!((words[2].t, words[2].end), (27.819, None));
    assert_eq!(words[3].end, Some(28.198));
}

#[test]
fn lines_without_usable_words_stay_line_synced() {
    let lines = parse_lyricsfile(FILE).unwrap();
    assert!(lines[1].words.is_none());
    assert!(lines[2].words.is_none(), "words that differ from the line");
}

#[test]
fn unspaced_scripts_keep_their_fragments() {
    let yaml = "lines:\n- text: 無敵の笑顔\n  start_ms: 0\n  words:\n  - text: 無敵\n    start_ms: 0\n  - text: の\n    start_ms: 400\n  - text: 笑顔\n    start_ms: 600\n";
    let lines = parse_lyricsfile(yaml).unwrap();
    let words = lines[0].words.as_ref().unwrap();
    assert_eq!(words.len(), 3);
    assert!(words.iter().all(|w| !w.gap));
}

#[test]
fn nothing_without_words_or_valid_yaml() {
    assert!(parse_lyricsfile("lines:\n- text: a\n  start_ms: 1\n").is_none());
    assert!(parse_lyricsfile("lines: null").is_none());
    assert!(parse_lyricsfile("lines: [").is_none());
    assert!(parse_lyricsfile("").is_none());
}
