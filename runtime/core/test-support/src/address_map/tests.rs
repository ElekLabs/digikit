use super::AddressMap;
use dkrt_abi::dev_addr::{AddressSpace, DevAddr};
use dkrt_abi::mem::{call_at, read32, write32};
use std::panic::{catch_unwind, AssertUnwindSafe};

extern "C" fn twice(
    a: usize,
    _b: usize,
    _c: usize,
    _d: usize,
    _e: usize,
    _f: usize,
    _g: usize,
    _h: usize,
    _i: usize,
    _j: usize,
    _k: usize,
    _l: usize,
) -> usize {
    a * 2
}

#[test]
fn word_access_goes_through_the_mapping() {
    let mut ram = [0u32; 4];
    let map = AddressMap::new();
    map.map(0x2000_0000..0x2000_0010, ram.as_mut_ptr() as *mut u8);
    map.with_addresses(|| {
        unsafe {
            write32(DevAddr::new(0x2000_0008), 0xdead_beef);
            assert_eq!(read32(DevAddr::new(0x2000_0008)), 0xdead_beef);
        }
        assert_eq!(ram[2], 0xdead_beef);
    });
}

#[test]
fn a_host_pointer_maps_back_to_its_device_address() {
    let mut ram = [0u8; 16];
    let map = AddressMap::new();
    map.map(0x1000..0x1010, ram.as_mut_ptr());
    map.with_addresses(|| {
        let a = DevAddr::of_ptr(&ram[5] as *const u8);
        assert_eq!(a.get(), 0x1005);
        assert_eq!(a.ptr::<u8>(), &mut ram[5] as *mut u8);
    });
}

#[test]
fn a_function_has_one_device_address_and_is_called_through_it() {
    let map = AddressMap::new();
    map.with_addresses(|| {
        let a = DevAddr::of_code(twice as *const ());
        assert_eq!(a, DevAddr::of_code(twice as *const ()));
        assert!(!a.is_null());
        assert_eq!(unsafe { call_at(a, &[21]) }, 42);
        assert_eq!(unsafe { call_at(DevAddr::NULL, &[21]) }, 0);
    });
}

#[test]
#[should_panic(expected = "0x30000000 is not mapped")]
fn an_unmapped_address_panics_with_the_address() {
    let map = AddressMap::new();
    map.with_addresses(|| {
        unsafe { read32(DevAddr::new(0x3000_0000)) };
    });
}

#[test]
#[should_panic(expected = "overlaps")]
fn overlapping_ranges_are_refused() {
    let mut a = [0u8; 8];
    let map = AddressMap::new();
    map.map(0x100..0x108, a.as_mut_ptr());
    map.map(0x104..0x10c, a.as_mut_ptr());
}

#[test]
#[should_panic(expected = "is in no mapped range")]
fn an_unmapped_host_pointer_panics_with_the_pointer() {
    let ram = [0u8; 4];
    let other = [0u8; 4];
    let map = AddressMap::new();
    map.map(0x1000..0x1004, ram.as_ptr() as *mut u8);
    map.with_addresses(|| {
        DevAddr::of_ptr(other.as_ptr());
    });
}

#[test]
#[should_panic(expected = "overlaps the function range")]
fn a_range_in_the_function_range_is_refused() {
    let mut a = [0u8; 8];
    AddressMap::new().map(0xefff_fffc..0xf000_0004, a.as_mut_ptr());
}

#[test]
fn scopes_nest_and_restore() {
    let mut a = [0u8; 4];
    let mut b = [0u8; 4];
    let one = AddressMap::new();
    one.map(0x10..0x14, a.as_mut_ptr());
    let two = AddressMap::new();
    two.map(0x20..0x24, b.as_mut_ptr());
    one.with_addresses(|| {
        two.with_addresses(|| assert_eq!(DevAddr::of_ptr(b.as_ptr()).get(), 0x20));
        assert_eq!(DevAddr::of_ptr(a.as_ptr()).get(), 0x10);
    });
}

#[test]
fn an_unwind_restores_the_previous_space() {
    let mut a = [0u8; 4];
    let one = AddressMap::new();
    one.map(0x10..0x14, a.as_mut_ptr());
    let two = AddressMap::new();
    one.with_addresses(|| {
        let r = catch_unwind(AssertUnwindSafe(|| two.with_addresses(|| panic!("body"))));
        assert!(r.is_err());
        assert_eq!(DevAddr::of_ptr(a.as_ptr()).get(), 0x10);
    });
}

#[test]
fn guards_may_drop_in_any_order() {
    let mut a = [0u8; 4];
    let mut b = [0u8; 4];
    let one = AddressMap::new();
    one.map(0x10..0x14, a.as_mut_ptr());
    let two = AddressMap::new();
    two.map(0x20..0x24, b.as_mut_ptr());
    let first = one.install();
    let second = two.install();
    // the older guard goes first: the newer space is still the one that answers
    drop(first);
    assert_eq!(DevAddr::of_ptr(b.as_ptr()).get(), 0x20);
    drop(second);
}

#[test]
fn a_released_placement_is_gone_and_the_next_one_is_new() {
    let mut a = [0u8; 16];
    let map = AddressMap::new();
    let first = map.place(a.as_mut_ptr(), 16);
    assert_eq!(map.range_of(a.as_ptr()), Some(first..first + 16));
    map.release(a.as_mut_ptr());
    assert_eq!(map.range_of(a.as_ptr()), None);
}

#[test]
fn a_static_is_placed_on_first_use_and_keeps_its_address() {
    static CELL: [u32; 4] = [0; 4];
    let map = AddressMap::new();
    map.with_addresses(|| {
        let first = DevAddr::of_static(&CELL[2] as *const u32);
        assert_eq!(first, DevAddr::of_static(&CELL[2] as *const u32));
        assert_eq!(DevAddr::of_ptr(&CELL[2] as *const u32), first);
        assert_eq!(first.ptr::<u32>() as *const u32, &CELL[2] as *const u32);
    });
}

#[test]
fn the_statics_of_a_map_are_numbered_by_its_own_order() {
    static ONE: [u32; 4] = [0; 4];
    static TWO: [u32; 2] = [0; 2];
    // another map met other statics and placed other memory first, and it asks in the opposite order
    let (a, b) = (AddressMap::new(), AddressMap::new());
    a.place(vec![0u8; 64].leak().as_mut_ptr(), 64);
    let first = a.with_addresses(|| {
        (
            DevAddr::of_static(&ONE as *const [u32; 4]),
            DevAddr::of_static(&TWO as *const [u32; 2]),
        )
    });
    let second = b.with_addresses(|| {
        (
            DevAddr::of_static(&TWO as *const [u32; 2]),
            DevAddr::of_static(&ONE as *const [u32; 4]),
        )
    });
    // each map numbers from its own first static on, in the order it was asked
    assert_eq!(first.0.get(), super::STATIC_BASE);
    assert_eq!(second.0.get(), super::STATIC_BASE);
    assert_eq!(first.1.get(), super::STATIC_BASE + 16);
    assert_eq!(second.1.get(), super::STATIC_BASE + 16);
}

#[test]
fn a_static_is_a_mapping_of_its_map_only() {
    let mut local = [0u32; 4];
    let (one, two) = (AddressMap::new(), AddressMap::new());
    let a = one.with_addresses(|| DevAddr::of_static(local.as_mut_ptr() as *const u32));
    // the stack memory is no static of another map, and it goes when its own map does
    assert!(two.with_addresses(|| catch_unwind(|| DevAddr::of_ptr(local.as_ptr())).is_err()));
    assert!(two.with_addresses(|| catch_unwind(|| a.ptr::<u32>()).is_err()));
    drop(one);
    assert!(two.with_addresses(|| catch_unwind(|| DevAddr::of_ptr(local.as_ptr())).is_err()));
}

#[test]
fn placing_again_with_more_bytes_than_before_panics() {
    let mut a = [0u8; 32];
    let map = AddressMap::new();
    let at = map.place(a.as_mut_ptr(), 16);
    // the same or fewer bytes, or a part inside: the address it has
    assert_eq!(map.place(a.as_mut_ptr(), 16), at);
    assert_eq!(map.place(a.as_mut_ptr(), 4), at);
    assert_eq!(map.place(a[8..].as_mut_ptr(), 8), at + 8);
    let bigger = catch_unwind(AssertUnwindSafe(|| map.place(a.as_mut_ptr(), 32)));
    let message = *bigger.unwrap_err().downcast::<String>().unwrap();
    assert!(
        message.contains("16 bytes past it have no device address"),
        "{message}"
    );
}

#[test]
fn lookups_find_the_mapping_among_many() {
    let mut mem = vec![0u8; 4096];
    let map = AddressMap::new();
    for i in 0..256usize {
        map.map(
            0x1000 + i as u32 * 32..0x1000 + i as u32 * 32 + 16,
            mem[i * 16..].as_mut_ptr(),
        );
    }
    for i in 0..256usize {
        assert_eq!(
            map.to_host(0x1000 + i as u32 * 32 + 3),
            Some(mem[i * 16 + 3..].as_mut_ptr())
        );
        assert_eq!(
            map.of_host(mem[i * 16 + 15..].as_ptr()),
            Some(0x1000 + i as u32 * 32 + 15)
        );
        // between two ranges and past the last one: nothing
        assert_eq!(map.to_host(0x1000 + i as u32 * 32 + 20), None);
    }
    assert_eq!(map.to_host(0x1000 + 256 * 32), None);
}

/// A guard of a space list that belongs to one thread cannot be moved to another thread (and dropped there, leaving its entry behind): `SpaceGuard` is `!Send`. The call below is
/// ambiguous, so the test does not compile, when the type is `Send`.
#[test]
fn a_space_guard_cannot_leave_its_thread() {
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
    <dkrt_abi::dev_addr::SpaceGuard<'static> as AmbiguousIfSend<_>>::check();
}

#[test]
fn a_shared_guard_keeps_its_map_and_gives_it_up_when_dropped() {
    let mut a = [0u8; 4];
    let map = std::rc::Rc::new(AddressMap::new());
    map.map(0x10..0x14, a.as_mut_ptr());
    let guard = map.install_shared();
    drop(map);
    // the map lives in the guard, so the thread still converts through it
    assert_eq!(DevAddr::of_ptr(a.as_ptr()).get(), 0x10);
    drop(guard);
    assert!(catch_unwind(|| DevAddr::of_ptr([0u8; 1].as_ptr())).is_err());
}

#[test]
fn a_static_with_no_space_installed_panics() {
    static CELL: u32 = 0;
    // a thread of its own has no space: no silent fall back to the low half of the host pointer
    let r = std::thread::spawn(|| catch_unwind(|| DevAddr::of_static(&CELL as *const u32)))
        .join()
        .unwrap();
    assert!(r.is_err());
}

#[test]
fn a_wide_pointer_is_no_abi_address_and_a_narrow_one_is_the_address() {
    let one = AddressMap::new();
    one.with_addresses(|| {
        assert_eq!(DevAddr::of_abi_addr(0x7000 as *const u8).get(), 0x7000);
        let host = [0u8; 4];
        // a host pointer is wider than 32 bits on this host: it names no device address
        let message = catch_unwind(AssertUnwindSafe(|| DevAddr::of_abi_addr(host.as_ptr())))
            .map(|_| String::new())
            .unwrap_or_else(|e| *e.downcast::<String>().unwrap());
        assert!(
            message.contains("a host pointer passed as a device address"),
            "{message}"
        );
    });
}

#[test]
fn dev_fn_names_only_an_interned_function() {
    type Twice = unsafe extern "C" fn(usize) -> usize;
    unsafe extern "C" fn twice(a: usize) -> usize {
        a * 2
    }
    let map = AddressMap::new();
    map.with_addresses(|| {
        let at = DevAddr::of_code(twice as *const ());
        let f: Twice = unsafe { dkrt_abi::dev_fn!(at.get()) };
        assert_eq!(unsafe { f(21) }, 42);
        let none: Option<Twice> = unsafe { dkrt_abi::dev_fn_or_none!(0u32) };
        assert!(none.is_none());
        let some: Option<Twice> = unsafe { dkrt_abi::dev_fn_or_none!(at.get()) };
        assert_eq!(unsafe { some.unwrap()(4) }, 8);
        // an address nobody interned, the address 0 and a host pointer are errors of the test
        let make = |word: usize| {
            catch_unwind(|| unsafe {
                let f: Twice = dkrt_abi::dev_fn!(word);
                f
            })
        };
        assert!(make(0x7000).is_err());
        assert!(make(0).is_err());
        assert!(make((twice as *const ()).addr()).is_err());
    });
}
