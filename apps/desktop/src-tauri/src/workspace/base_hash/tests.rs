use super::*;
use digi_control::firmware::sha256_hex;

#[test]
fn an_unchanged_file_is_hashed_once_and_a_changed_one_again() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("working");
    let file = dir.path().join("base.img");
    fs::write(&file, [1u8; 64]).unwrap();
    let cache = BaseHash::in_folder(&work);
    let first = cache.of(&file).unwrap();
    assert_eq!(first, sha256_hex(&[1u8; 64]));
    // same size and time: the cache answers, even if its stored hash is what the file no longer gives
    let stored = fs::read_to_string(work.join(CACHE)).unwrap();
    fs::write(work.join(CACHE), stored.replace(&first, &"a".repeat(64))).unwrap();
    assert_eq!(cache.of(&file).unwrap(), "a".repeat(64));
    // another size: read again
    fs::write(&file, [2u8; 65]).unwrap();
    assert_eq!(cache.of(&file).unwrap(), sha256_hex(&[2u8; 65]));
}
