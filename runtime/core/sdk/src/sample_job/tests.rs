extern crate std;
use super::*;
#[test]
fn track_table_bounds_zero_and_overlap() {
    let mut r = [0u8; 32];
    let image = [0u8; 1024];
    for (i, v) in [(0, 2u32), (8, 0), (12, 512)] {
        r[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    assert!(valid_tracks(&r, &image));
    let set =
        |r: &mut [u8; 32], i: usize, v: u32| r[i..i + 4].copy_from_slice(&v.to_le_bytes());
    for (word, value) in [
        (0, 1u32),
        (8, 4),
        (8, 513),
        (12, 770),
        (12, 1022),
        (12, 2),
        (16, 1),
        (28, 1),
        (8, u32::MAX - 3),
    ] {
        let mut bad = r;
        set(&mut bad, word, value);
        assert!(!valid_tracks(&bad, &image), "word {word} = {value}");
    }
    let mut dirty = image;
    dirty[600] = 1;
    assert!(!valid_tracks(&r, &dirty));
    assert!(!valid_tracks(&r, &image[..767]));
}
