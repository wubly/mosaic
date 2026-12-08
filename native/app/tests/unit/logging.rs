use super::*;

#[test]
fn large_logs_rotate_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mosaic.log");
    std::fs::write(&path, vec![b'x'; LIMIT as usize + 1]).unwrap();
    let log = Rotating::open(path.clone());
    assert_eq!(log.written, 0);
    assert!(dir.path().join("mosaic.log.1").exists());
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
}

#[test]
fn a_storm_of_failed_presents_rebuilds_once_per_cooldown() {
    let mut storm = Storm::default();
    let t = Instant::now();
    let ms = |n: u64| t + Duration::from_millis(n);
    // A few failures, spread out, are left to iced.
    for i in 0..100 {
        assert!(!storm.failed(ms(i * 100)));
    }
    let t2 = 20_000;
    let fired: Vec<bool> = (0..STORM_FAILURES as u64)
        .map(|i| storm.failed(ms(t2 + i)))
        .collect();
    assert_eq!(fired.iter().filter(|f| **f).count(), 1);
    assert!(fired[STORM_FAILURES as usize - 1]);
    // The rebuilt window gets time before another rebuild.
    for i in 0..100 {
        assert!(!storm.failed(ms(t2 + 100 + i)));
    }
    let again = t2 + REBUILD_COOLDOWN.as_millis() as u64 + 100;
    let refired = (0..STORM_FAILURES as u64).any(|i| storm.failed(ms(again + i)));
    assert!(refired);
}

#[test]
fn small_logs_append() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mosaic.log");
    std::fs::write(&path, "old\n").unwrap();
    let log = Rotating::open(path);
    assert_eq!(log.written, 4);
    assert!(!dir.path().join("mosaic.log.1").exists());
}
