use super::*;
use dkrt_sound_memory::{FakeMemory, Memory};

fn key(seed: u8) -> Option<Key> {
    Key::of(&FileId {
        size: 100,
        flags: ID_HASH_VALID,
        hash_kind: 1,
        hash: [seed; 32],
        ..FileId::empty()
    })
}

struct Rig {
    memory: FakeMemory<super::super::source::SampleSource>,
    catalogue: Catalogue,
}

impl Rig {
    fn new() -> Self {
        Rig {
            memory: FakeMemory::new(256),
            catalogue: Catalogue::new(),
        }
    }

    fn add(&mut self, frames: u32, channels: u32, seed: u8) -> usize {
        let planes = Planes { frames, channels };
        let region = self.memory.reserve(planes.bytes()).unwrap();
        self.catalogue.add(region, planes, key(seed)).unwrap()
    }
}

#[test]
fn a_stereo_handle_has_its_right_plane_after_its_left_one_and_mono_has_one() {
    let mut r = Rig::new();
    let a = r.add(3000, 2, 1);
    let h = r.catalogue.handle(a);
    assert_eq!(
        (h.base_l, h.base_r, h.frames, h.rate, h.channels, h.token),
        (0x1014_c400, 0x1014_cc00, 3000, 48_000, 2, 1)
    );
    let b = r.add(10, 1, 2);
    let h = r.catalogue.handle(b);
    assert_eq!((h.base_l, h.base_r), (0x1014_d400, 0x1014_d400));
}

#[test]
fn an_equal_ready_file_is_shared_until_its_last_user_releases_it() {
    let mut r = Rig::new();
    let a = r.add(3000, 2, 1);
    assert_eq!(
        r.catalogue.share(key(1)),
        None,
        "a loading entry is not shared"
    );
    r.catalogue.publish(a);
    assert_eq!(r.catalogue.share(key(1)), Some(a));
    let token = r.catalogue.handle(a).token;
    r.catalogue.release(a as u32, token);
    assert!(r.catalogue.current(a as u32, token));
    r.catalogue.release(a as u32, token);
    assert!(!r.catalogue.current(a as u32, token));
    // the cached entry starts a new life: the old handle stays stale
    assert_eq!(r.catalogue.share(key(1)), Some(a));
    assert_ne!(r.catalogue.handle(a).token, token);
    r.catalogue.release(a as u32, token);
    assert!(r.catalogue.current(a as u32, r.catalogue.handle(a).token));
}

#[test]
fn the_cached_entry_that_was_released_first_goes_first() {
    let mut r = Rig::new();
    let entries = [r.add(10, 1, 0), r.add(10, 1, 1), r.add(10, 1, 2)];
    for e in entries {
        r.catalogue.publish(e);
    }
    assert_eq!(r.catalogue.oldest_cached(), None);
    for e in [entries[1], entries[0]] {
        let token = r.catalogue.handle(e).token;
        r.catalogue.release(e as u32, token);
    }
    assert_eq!(r.catalogue.oldest_cached(), Some(entries[1]));
    let mut regions = [Region::default(); ENTRIES];
    assert_eq!(r.catalogue.cached(&mut regions).len(), 2);
}

#[test]
fn a_file_without_a_hash_is_never_shared() {
    let mut r = Rig::new();
    let planes = Planes {
        frames: 10,
        channels: 1,
    };
    let region = r.memory.reserve(planes.bytes()).unwrap();
    let a = r
        .catalogue
        .add(region, planes, Key::of(&FileId::empty()))
        .unwrap();
    r.catalogue.publish(a);
    assert_eq!(r.catalogue.share(Key::of(&FileId::empty())), None);
}
