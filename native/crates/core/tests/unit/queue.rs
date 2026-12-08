use super::*;

fn t(id: u64) -> Track {
    serde_json::from_value(serde_json::json!({
        "id": id, "source": "soundcloud", "title": format!("t{id}"), "artist": "a"
    }))
    .unwrap()
}

fn ids(q: &Queue) -> Vec<String> {
    q.list.iter().map(|t| t.id.key()).collect()
}

fn queue(ids: &[u64], index: isize) -> Queue {
    Queue {
        list: ids.iter().map(|i| t(*i)).collect(),
        index,
    }
}

#[test]
fn play_dedupes_and_inserts_target() {
    let mut q = Queue::default();
    q.play(&t(3), Some(&[t(1), t(2), t(1), t(3)]));
    assert_eq!(ids(&q), ["1", "2", "3"]);
    assert_eq!(q.index, 2);
    q.play(&t(9), Some(&[t(1), t(2)]));
    assert_eq!(ids(&q), ["9", "1", "2"]);
    assert_eq!(q.index, 0);
    q.play(&t(5), None);
    assert_eq!(ids(&q), ["5"]);
}

#[test]
fn add_variants() {
    let mut q = Queue::default();
    assert!(matches!(q.add(&t(1)), QueueOutcome::PlayNow(..)));
    let mut q = queue(&[1], 0);
    assert!(matches!(q.add(&t(1)), QueueOutcome::AlreadyQueued));
    assert_eq!(q.add(&t(2)).toast().as_deref(), Some("Added to queue"));
    assert_eq!(ids(&q), ["1", "2"]);
}

#[test]
fn enqueue_many_variants() {
    let mut q = Queue::default();
    assert!(matches!(q.enqueue_many(&[]), QueueOutcome::Nothing));
    assert!(matches!(
        q.enqueue_many(&[t(1), t(2)]),
        QueueOutcome::PlayNow(_, Some(_))
    ));
    let mut q = queue(&[1], 0);
    assert!(matches!(
        q.enqueue_many(&[t(1)]),
        QueueOutcome::AlreadyQueued
    ));
    let o = q.enqueue_many(&[t(1), t(2), t(3)]);
    assert_eq!(o.toast().as_deref(), Some("Added 2 tracks to the queue"));
    let o = q.enqueue_many(&[t(4)]);
    assert_eq!(o.toast().as_deref(), Some("Added 1 track to the queue"));
}

#[test]
fn play_next_moves_after_current() {
    let mut q = queue(&[1, 2, 3, 4], 1);
    q.play_next(&t(4));
    assert_eq!(ids(&q), ["1", "2", "4", "3"]);
    assert_eq!(q.index, 1);
    q.play_next(&t(1));
    assert_eq!(ids(&q), ["2", "1", "4", "3"]);
    assert_eq!(q.index, 0);
    let mut e = Queue::default();
    assert!(matches!(e.play_next(&t(1)), QueueOutcome::PlayNow(..)));
}

#[test]
fn remove_adjusts_index() {
    let mut q = queue(&[1, 2, 3], 1);
    q.remove(1);
    assert_eq!(ids(&q), ["1", "2", "3"]);
    q.remove(0);
    assert_eq!((ids(&q), q.index), (vec!["2".into(), "3".into()], 0));
    q.remove(1);
    assert_eq!((ids(&q), q.index), (vec!["2".into()], 0));
}

#[test]
fn reorder_follows_current() {
    let mut q = queue(&[1, 2, 3], 0);
    q.reorder(vec![t(3), t(1), t(2)]);
    assert_eq!(q.index, 1);
}

#[test]
fn clear_keeps_current() {
    let mut q = queue(&[1, 2, 3], 1);
    q.clear();
    assert_eq!((ids(&q), q.index), (vec!["2".into()], 0));
    let mut e = Queue::default();
    e.clear();
    assert_eq!(e.index, -1);
}

#[test]
fn radio_excludes_seed_duplicates() {
    let l = Queue::radio_list(&t(1), vec![t(2), t(1), t(3)]);
    assert_eq!(
        l.iter().map(|t| t.id.key()).collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
}

#[test]
fn next_index_matrix() {
    let q = queue(&[1, 2, 3], 1);
    let n = |q: &Queue, d, s, r| q.next_index_with(d, s, r, |_| 0);
    assert_eq!(n(&q, 1, false, Repeat::Off), Some(2));
    assert_eq!(n(&q, -1, false, Repeat::Off), Some(0));
    let end = queue(&[1, 2, 3], 2);
    assert_eq!(n(&end, 1, false, Repeat::Off), None);
    assert_eq!(n(&end, 1, false, Repeat::All), Some(0));
    assert_eq!(n(&end, 1, false, Repeat::One), None);
    let start = queue(&[1, 2, 3], 0);
    assert_eq!(n(&start, -1, false, Repeat::Off), Some(0));
    let single = queue(&[1], 0);
    assert_eq!(n(&single, 1, true, Repeat::Off), None);
}

#[test]
fn shuffle_never_picks_current() {
    let q = queue(&[1, 2, 3], 1);
    let mut seq = [1usize, 1, 2].into_iter();
    assert_eq!(
        q.next_index_with(1, true, Repeat::Off, |_| seq.next().unwrap()),
        Some(2)
    );
    for _ in 0..200 {
        assert_ne!(q.next_index(1, true, Repeat::Off), Some(1));
    }
    assert_eq!(q.next_index_with(-1, true, Repeat::Off, |_| 0), Some(0));
}
