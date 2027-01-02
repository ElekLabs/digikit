use super::*;

#[test]
fn each_plane_is_whole_pages_and_the_right_one_follows_the_left() {
    let lay = |frames, channels| {
        let p = Planes { frames, channels };
        (p.pages(), p.bytes(), p.right())
    };
    assert_eq!(lay(3000, 2), (2, 16_384, 8192));
    assert_eq!(lay(2048, 1), (1, 4096, 0));
    assert_eq!(lay(2049, 2), (2, 16_384, 8192));
}
