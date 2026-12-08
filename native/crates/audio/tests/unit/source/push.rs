use std::sync::atomic::{AtomicBool, AtomicUsize};

use super::*;

fn ctx() -> SourceCtx {
    SourceCtx {
        duration_hint: None,
        out_rate: 48_000,
        buffering: Arc::new(|_| {}),
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

#[test]
fn chunks_carry_their_start_time_and_eof_ends_the_stream() {
    let (producer, handle) = push_pair(2.0, Some(30.0), |_| {});
    let mut stream = open(&handle, &ctx()).unwrap();
    assert_eq!(stream.duration(), Some(30.0));
    assert!(producer.write(vec![0.0; RATE as usize * 2]));
    producer.finish();
    let mut out = Vec::new();
    assert_eq!(stream.next_chunk(&mut out).unwrap(), Some(2.0));
    assert_eq!(out.len(), RATE as usize * 2);
    assert_eq!(stream.next_chunk(&mut out).unwrap(), None);
}

#[test]
fn idle_waits_return_empty_chunks_so_the_decoder_can_poll() {
    let (_producer, handle) = push_pair(0.0, None, |_| {});
    let mut stream = open(&handle, &ctx()).unwrap();
    let mut out = vec![1.0];
    assert_eq!(stream.next_chunk(&mut out).unwrap(), Some(0.0));
    assert!(out.is_empty());
}

#[test]
fn seeking_drops_queued_audio_and_asks_the_producer_except_for_the_initial_position() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let (producer, handle) = push_pair(5.0, None, move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    let mut stream = open(&handle, &ctx()).unwrap();
    stream.seek(5.0).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(producer.write(vec![0.0; 8]));
    stream.seek(60.0).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let mut out = Vec::new();
    assert_eq!(stream.next_chunk(&mut out).unwrap(), Some(60.0));
    assert!(out.is_empty(), "the queued packet was dropped");
}

#[test]
fn errors_surface_and_a_second_open_fails() {
    let (producer, handle) = push_pair(0.0, None, |_| {});
    let mut stream = open(&handle, &ctx()).unwrap();
    assert!(open(&handle, &ctx()).is_err());
    producer.fail("This track isn't available on Spotify in your region");
    let mut out = Vec::new();
    let err = stream.next_chunk(&mut out).unwrap_err();
    assert!(err.message.contains("region"));
}
