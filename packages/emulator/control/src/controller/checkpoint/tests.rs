use super::{QUIET_FRAMES, Quiet, RESUME_KEY};
use crate::controller::overlay_path;

#[test]
fn the_link_is_quiet_after_a_run_of_unchanged_frames() {
    let mut quiet = Quiet::default();
    assert!(
        !quiet.observe(5, 0, 1000),
        "the first look starts the count"
    );
    assert!(!quiet.observe(5, 0, 1000 + QUIET_FRAMES - 1));
    assert!(quiet.observe(5, 0, 1000 + QUIET_FRAMES));
}

#[test]
fn a_change_or_a_pending_byte_restarts_the_count() {
    let mut quiet = Quiet::default();
    quiet.observe(5, 0, 0);
    assert!(quiet.observe(5, 0, QUIET_FRAMES));
    assert!(!quiet.observe(6, 0, QUIET_FRAMES + 1), "a unit moved");
    assert!(!quiet.observe(6, 0, 2 * QUIET_FRAMES));
    assert!(quiet.observe(6, 0, 2 * QUIET_FRAMES + 1));
    assert!(
        !quiet.observe(6, 3, 10 * QUIET_FRAMES),
        "bytes pending: never quiet"
    );
    assert!(!quiet.observe(6, 0, 10 * QUIET_FRAMES + 1), "just drained");
    assert!(quiet.observe(6, 0, 11 * QUIET_FRAMES + 1));
}

/// The key a checkpoint publishes under is the one a load computes after a remount: same `card.key`, overlay and token in another
/// directory (another mtime, another path) give the same card identity; any change to them gives another.
#[test]
fn the_published_key_is_the_key_of_the_remounted_card() {
    use crate::controller::card_snapshot_key;
    let root = std::env::temp_dir().join(format!("digi-checkpoint-key-{}", std::process::id()));
    let (a, b) = (root.join("a"), root.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let key = |dir: &std::path::Path| card_snapshot_key(Some(&dir.join("card.img")), false);
    let write = |dir: &std::path::Path, overlay: &[u8], token: &str, mtime_skew: u64| {
        std::fs::write(dir.join("card.img"), vec![0u8; 1024]).unwrap();
        std::fs::write(dir.join("card.key"), "workbench:w1:base:100").unwrap();
        std::fs::write(overlay_path(&dir.join("card.img")), overlay).unwrap();
        std::fs::write(dir.join(RESUME_KEY), token).unwrap();
        let t = std::time::SystemTime::now() + std::time::Duration::from_secs(mtime_skew);
        std::fs::File::options()
            .write(true)
            .open(dir.join("card.img"))
            .unwrap()
            .set_modified(t)
            .unwrap();
    };
    write(&a, b"overlay", "tok", 0);
    write(&b, b"overlay", "tok", 3600);
    assert_eq!(key(&a), key(&b), "a remount in another place and time");
    write(&b, b"overlay2", "tok", 0);
    assert_ne!(key(&a), key(&b), "a further card change misses");
    write(&b, b"overlay", "tok2", 0);
    assert_ne!(key(&a), key(&b), "another checkpoint is another entry");
    std::fs::remove_file(b.join(RESUME_KEY)).unwrap();
    assert_ne!(
        key(&a),
        key(&b),
        "without the token it is the ready pair's key"
    );
    let _ = std::fs::remove_dir_all(&root);
}
