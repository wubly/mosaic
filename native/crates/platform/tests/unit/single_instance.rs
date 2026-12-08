use super::*;

#[test]
fn a_second_launch_hands_its_messages_to_the_first() {
    let who = format!("test-{}", std::process::id());
    let Instance::Primary(listener) = acquire_for(&who, &[]).unwrap() else {
        panic!("first launch must be primary");
    };
    let (tx, rx) = std::sync::mpsc::channel();
    serve(listener, move |m| {
        let _ = tx.send(m);
    });
    let messages = [FOCUS.to_string(), open_message("/m/a.mp3")];
    assert!(matches!(
        acquire_for(&who, &messages).unwrap(),
        Instance::Secondary
    ));
    let timeout = std::time::Duration::from_secs(2);
    assert_eq!(rx.recv_timeout(timeout).unwrap(), "focus");
    assert_eq!(rx.recv_timeout(timeout).unwrap(), "open /m/a.mp3");
}

#[test]
fn open_messages_round_trip() {
    assert_eq!(parse_open(&open_message("/m/a b.mp3")), Some("/m/a b.mp3"));
    assert_eq!(parse_open(FOCUS), None);
}
