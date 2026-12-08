use super::*;

#[test]
fn slugs_match_genius_urls() {
    assert_eq!(slug("Daft Punk", "Get Lucky"), "Daft-Punk-Get-Lucky");
    assert_eq!(
        slug("Simon & Garfunkel", "The Sound of Silence"),
        "Simon-and-Garfunkel-The-Sound-of-Silence"
    );
    assert_eq!(slug("Beyoncé", "Halo"), "Beyonce-Halo");
    assert_eq!(slug("AC/DC", "T.N.T."), "AC-DC-TNT");
}

#[test]
fn decodes_entities() {
    assert_eq!(
        decode("Don&#x27;t &amp; &quot;go&quot; &#65; &bogus; &#xZZ;"),
        "Don't & \"go\" A &bogus; &#xZZ;"
    );
}

const PAGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/genius.html"
));

#[test]
fn extracts_lyrics_from_fixture() {
    let lyrics = lyrics_from_html(PAGE).expect("lyrics");
    assert_eq!(
        lyrics,
        "First line of the song\nSecond line & more\nIt's a new verse\nFinal line here"
    );
    assert!(!lyrics.contains("Contributors"));
    assert!(!lyrics.contains("[Verse"));
    assert!(!lyrics.contains("Embed"));
}

#[test]
fn no_container_is_none() {
    assert_eq!(lyrics_from_html("<html><body>nothing</body></html>"), None);
}
