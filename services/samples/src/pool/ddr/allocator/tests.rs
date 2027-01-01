use super::*;

const BASE: u32 = 0x8053_1000;

fn pool(pages: u32) -> Allocator {
    let mut p = Allocator::empty();
    assert!(p.init(BASE, pages * PAGE_BYTES as u32));
    p
}

fn id(seed: u8) -> FileId {
    FileId {
        size: 100,
        hash_kind: 1,
        hash: [seed; 32],
        ..FileId::empty()
    }
}

#[test]
fn only_an_aligned_range_above_the_stock_writes_and_inside_the_alias_is_taken() {
    let mut p = Allocator::empty();
    assert!(p.init(BASE, 0x0ff8_0000));
    assert_eq!(p.free_frames(), 65_408 * PAGE_FRAMES);
    for (base, bytes) in [
        (0x8052_0000, 4096),
        (BASE + 2, 4096),
        (BASE, 0),
        (BASE, 100),
        (0x9fff_f000, 8192),
    ] {
        assert!(!p.init(base, bytes), "{base:#x} {bytes}");
    }
}

#[test]
fn a_stereo_block_has_its_right_plane_after_its_left_one() {
    let mut p = pool(256);
    let a = p.reserve(3000, 2, &id(1), true).unwrap();
    let h = p.handle(a);
    assert_eq!(
        (h.base_l, h.base_r, h.frames, h.rate, h.channels, h.token),
        (0x1014_c400, 0x1014_cc00, 3000, 48_000, 2, 1)
    );
    let b = p.reserve(10, 1, &id(2), true).unwrap();
    assert_eq!(p.layout(b).first_page, 4);
    assert_eq!(p.handle(b).base_l, p.handle(b).base_r);
}

#[test]
fn an_equal_ready_file_is_shared_and_stays_until_its_last_holder_releases_it() {
    let mut p = pool(256);
    let a = p.reserve(3000, 2, &id(1), true).unwrap();
    assert_eq!(p.share(&id(1), true), None, "a loading block is not shared");
    p.publish(a);
    assert_eq!(p.share(&id(1), true), Some(a));
    let token = p.handle(a).token;
    p.release(a as u32, token);
    assert!(p.current(a as u32, token));
    p.release(a as u32, token);
    assert!(!p.current(a as u32, token));
    // the cached block starts a new life: the old handle stays stale
    assert_eq!(p.share(&id(1), true), Some(a));
    assert_ne!(p.handle(a).token, token);
    p.release(a as u32, token);
    assert!(p.current(a as u32, p.handle(a).token));
}

#[test]
fn cached_blocks_count_as_room_and_the_oldest_goes_first() {
    let mut p = pool(30);
    let mut blocks = [0; 3];
    for (i, b) in blocks.iter_mut().enumerate() {
        *b = p.reserve(10 * PAGE_FRAMES, 1, &id(i as u8), true).unwrap();
        p.publish(*b);
    }
    assert_eq!(p.free_frames(), 0);
    assert_eq!(p.reserve(1, 1, &id(9), true), Err(Full::Space));
    for &b in &[blocks[1], blocks[0]] {
        let token = p.handle(b).token;
        p.release(b as u32, token);
    }
    assert_eq!(p.free_frames(), 20 * PAGE_FRAMES);
    p.reserve(10 * PAGE_FRAMES, 1, &id(9), true).unwrap();
    assert_eq!(p.share(&id(1), true), None, "released first, evicted first");
    assert_eq!(p.share(&id(0), true), Some(blocks[0]));
}

#[test]
fn an_aborted_block_gives_its_pages_back_in_one_run() {
    let mut p = pool(30);
    let a = p.reserve(10 * PAGE_FRAMES, 1, &id(1), true).unwrap();
    let b = p.reserve(10 * PAGE_FRAMES, 1, &id(2), true).unwrap();
    let c = p.reserve(10 * PAGE_FRAMES, 1, &id(3), true).unwrap();
    for x in [a, c, b] {
        p.abort(x);
    }
    assert_eq!(p.free_frames(), 30 * PAGE_FRAMES);
    assert_eq!(
        p.reserve(15 * PAGE_FRAMES + 1, 2, &id(4), true),
        Err(Full::Space)
    );
}
