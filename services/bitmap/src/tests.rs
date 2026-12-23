use super::*;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_test_support::address_map::AddressMap;

/// The map of the test's graph and mask, installed for the test: the words `publish` writes are device addresses of these.
fn mapped(g: &mut Graph, mask: &mut [u32; TILE_W]) -> AddressMap {
    let map = AddressMap::new();
    map.place(g as *mut Graph as *mut u8, core::mem::size_of::<Graph>());
    map.place(mask.as_mut_ptr() as *mut u8, core::mem::size_of_val(mask));
    map
}

fn tiles() -> [Tile; 4] {
    let mut t = [[0u32; TILE_W]; 4];
    for (k, tile) in t.iter_mut().enumerate() {
        for (c, w) in tile.iter_mut().enumerate() {
            *w = 0x8000_0000 >> (k + c % 15);
        }
    }
    t
}

#[test]
fn publish_writes_the_header_the_cell_reads_and_retract_withdraws_it() {
    let mut g = NONE;
    let mut mask = [0u32; TILE_W];
    let map = mapped(&mut g, &mut mask);
    let _space = map.install();
    let gp = &mut g as *mut Graph;
    let t = tiles();
    unsafe {
        assert!(is_empty(gp));
        publish(gp, mask.as_mut_ptr(), &t, true, |p| {
            DevAddr::of_ptr(p).get()
        });
        assert!(!is_empty(gp));
        assert_eq!(tiles_of(gp), Some(t));
        assert_eq!(*unipolar_word(gp), 1);
        assert!(mask.iter().all(|w| *w == MASK_WORD));
        // vector header: begin, end and end of storage over four 28-byte Bitmaps
        let begin = DevAddr::of_ptr(addr_of_mut!(g.elems)).get();
        assert_eq!(g.vec, [begin, begin + 112, begin + 112]);
        for k in 0..4 {
            let e = g.elems[k];
            assert_eq!(&e[1..4], &[TILE_W as u32, 15, 1]);
            assert_eq!(e[4], DevAddr::of_ptr(addr_of_mut!(g.tiles[k])).get());
            assert_eq!((e[5], e[6]), (DevAddr::of_ptr(mask.as_ptr()).get(), 0));
        }
        retract(gp);
        assert!(is_empty(gp));
        assert_eq!(tiles_of(gp), None);
    }
}

#[test]
fn the_vtable_word_of_each_element_is_addressable_and_the_digest_follows_the_tiles() {
    let mut g = NONE;
    let mut mask = [0u32; TILE_W];
    let map = mapped(&mut g, &mut mask);
    let _space = map.install();
    let gp = &mut g as *mut Graph;
    unsafe {
        assert_eq!(digest(7, gp, 1), 7, "an unpublished graph changes nothing");
        publish(gp, mask.as_mut_ptr(), &tiles(), false, |p| {
            DevAddr::of_ptr(p).get()
        });
        for k in 0..4 {
            write_volatile(vtable_word(gp, k), 0x1000 + k as u32);
        }
        assert_eq!(g.elems.map(|e| e[0]), [0x1000, 0x1001, 0x1002, 0x1003]);
        let a = digest(0, gp, 1);
        assert_ne!(a, digest(0, gp, 2));
        assert_ne!(a, 0);
    }
}
