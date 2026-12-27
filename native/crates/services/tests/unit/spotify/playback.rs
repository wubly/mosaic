use super::*;

#[test]
fn track_uris_parse_and_garbage_does_not() {
    assert!(parse_uri("spotify:track:4uLU6hMCjMI75M1A2tKUQC").is_some());
    assert!(parse_uri("not a uri").is_none());
    assert!(parse_uri("").is_none());
}

fn soloist(enabled: bool, key: &str) -> SoloistSettings {
    SoloistSettings {
        enabled,
        api_key: key.into(),
        ..Default::default()
    }
}

#[test]
fn librespot_goes_first_and_the_picked_fallback_takes_over() {
    let web = soloist(false, "key");
    let sol = soloist(true, "key");
    assert_eq!(choose(true, &web, false), Kind::Librespot);
    assert_eq!(choose(true, &sol, false), Kind::Librespot);
    assert_eq!(choose(true, &web, true), Kind::Web);
    assert_eq!(choose(true, &sol, true), Kind::Soloist);
    assert_eq!(
        choose(true, &soloist(true, " "), true),
        Kind::Web,
        "Soloist can't run without a key"
    );
}

#[test]
fn linux_uses_soloist_once_a_key_is_saved() {
    assert_eq!(choose(false, &soloist(false, "key"), false), Kind::Soloist);
    assert_eq!(choose(false, &soloist(false, ""), false), Kind::Librespot);
    assert_eq!(choose(false, &soloist(false, ""), true), Kind::Librespot);
}

#[test]
fn a_refused_account_stays_on_the_fallback_but_a_hiccup_passes() {
    let now = Instant::now();
    let later = now + LIBRESPOT_REST;
    for lasting in [KEY_REFUSED, NEEDS_PREMIUM, NO_LOGIN] {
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
