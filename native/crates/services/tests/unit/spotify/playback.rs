use super::*;

#[test]
fn track_uris_parse_and_garbage_does_not() {
    assert!(parse_uri("spotify:track:4uLU6hMCjMI75M1A2tKUQC").is_some());
    assert!(parse_uri("not a uri").is_none());
    assert!(parse_uri("").is_none());
}

fn soloist(key: &str) -> SoloistSettings {
    SoloistSettings {
        api_key: key.into(),
        ..Default::default()
    }
}

#[test]
fn librespot_then_soloist_then_the_web_view() {
    use Kind::*;
    assert_eq!(chain(true, &soloist("key")), [Librespot, Soloist, Web]);
    assert_eq!(
        chain(true, &soloist(" ")),
        [Librespot, Web],
        "Soloist can't run without a key"
    );
    assert_eq!(chain(false, &soloist("key")), [Librespot, Soloist]);
    assert_eq!(chain(false, &soloist("")), [Librespot]);
}

#[test]
fn a_resting_player_is_skipped_and_the_last_one_always_plays() {
    use Kind::*;
    let all = [Librespot, Soloist, Web];
    assert_eq!(choose(&all, |_| false), Librespot);
    assert_eq!(choose(&all, |k| k == Librespot), Soloist);
    assert_eq!(choose(&all, |k| k != Web), Web);
    assert_eq!(choose(&all, |k| k == Soloist), Librespot);
    assert_eq!(choose(&all, |_| true), Web);
    assert_eq!(choose(&[Librespot], |_| true), Librespot);
}

#[test]
fn a_refused_account_stays_on_the_fallback_but_a_hiccup_passes() {
    let now = Instant::now();
    let later = now + BACKEND_REST;
    for lasting in [KEY_REFUSED, NEEDS_PREMIUM, NO_LOGIN, NOT_PAIRED] {
        assert!(!Rest::after(lasting, now).over(later), "{lasting}");
    }
    let passing = Rest::after(UNAVAILABLE, now);
    assert!(!passing.over(now));
    assert!(passing.over(later));
}

#[test]
fn a_newer_load_or_a_stop_replaces_the_one_in_progress() {
    let first = begin_load();
    assert!(first.current());
    let second = begin_load();
    assert!(!first.current());
    assert!(second.current());
    cancel_loads();
    assert!(!second.current());
}
