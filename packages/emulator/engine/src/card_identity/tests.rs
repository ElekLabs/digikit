use super::*;
use crate::{
    cards::RESUME_KEY,
    overlay::{overlay_path, set_aside_overlay},
};

#[test]
fn the_card_snapshot_key_follows_the_saved_overlay() {
    let dir = std::env::temp_dir().join(format!("digi-card-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let card = dir.join("card");
    std::fs::write(&card, vec![0u8; 512]).unwrap();
    let _ = std::fs::remove_file(overlay_path(&card));
    let key = || card_snapshot_key(Some(&card), false);
    let none = key();
    assert_eq!(none, key(), "stable");
    std::fs::write(overlay_path(&card), b"overlay one").unwrap();
    let one = key();
    assert_ne!(none, one, "overlay created");
    assert_eq!(one, key(), "same content");
    std::fs::write(overlay_path(&card), b"overlay two").unwrap();
    assert_ne!(one, key(), "overlay content changed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn setting_the_overlay_aside_keeps_it_and_returns_the_key_to_a_card_without_one() {
    let dir = std::env::temp_dir().join(format!("digi-card-aside-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let card = dir.join("card");
    std::fs::write(&card, vec![0u8; 512]).unwrap();
    let _ = std::fs::remove_file(overlay_path(&card));
    assert_eq!(set_aside_overlay(&card).unwrap(), None);
    let none = card_snapshot_key(Some(&card), false);
    std::fs::write(overlay_path(&card), b"old overlay").unwrap();
    assert_ne!(none, card_snapshot_key(Some(&card), false));
    let aside = set_aside_overlay(&card).unwrap().unwrap();
    assert!(!overlay_path(&card).exists());
    assert_eq!(std::fs::read(&aside).unwrap(), b"old overlay");
    assert!(
        aside
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("overlay.bin.set-aside-")
    );
    assert_eq!(none, card_snapshot_key(Some(&card), false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A card file of `len` zero bytes in a new dir under `root`, with `card.key` text `key` when given.
fn card_in(root: &std::path::Path, name: &str, key: Option<&str>) -> std::path::PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let card = dir.join("card.img");
    std::fs::write(&card, vec![0u8; 512]).unwrap();
    if let Some(key) = key {
        std::fs::write(dir.join("card.key"), key).unwrap();
    }
    card
}

#[test]
fn a_card_with_a_content_id_gives_the_same_key_in_every_worktree() {
    let root = std::env::temp_dir().join(format!("digi-card-id-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a = card_in(&root, "lane-a", Some("abc"));
    let b = card_in(&root, "lane-b", Some("abc\n"));
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&b)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let key = |card: &std::path::Path| card_snapshot_key(Some(card), false);
    assert_eq!(key(&a), key(&b), "same content id, other path and mtime");
    let other = card_in(&root, "lane-c", Some("abd"));
    assert_ne!(key(&a), key(&other), "other content id");
    std::fs::write(overlay_path(&b), b"saved writes").unwrap();
    assert_ne!(key(&a), key(&b), "other overlay");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_card_without_a_content_id_never_matches_at_another_path() {
    let root = std::env::temp_dir().join(format!("digi-card-noid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a = card_in(&root, "lane-a", None);
    let b = card_in(&root, "lane-b", None);
    let key = |card: &std::path::Path| card_snapshot_key(Some(card), false);
    assert_ne!(key(&a), key(&b));
    assert_eq!(key(&a), key(&a));
    let _ = std::fs::remove_dir_all(&root);
}

/// The key a checkpoint publishes under is the one a load computes after a remount: same `card.key`, overlay and token in another
/// directory (another mtime, another path) give the same card identity; any change to them gives another.
#[test]
fn the_published_key_is_the_key_of_the_remounted_card() {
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
