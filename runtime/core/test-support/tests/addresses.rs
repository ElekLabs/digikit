//! The device addresses a `FakeCore` hands out through `DevAddr`: the same for a fresh core, per core when several live, and loud for memory nobody placed.
use dkrt_abi::dev_addr::DevAddr;
use dkrt_test_support::FakeCore;

#[test]
fn a_fresh_core_gives_the_same_object_the_same_address() {
    let (a, b) = (Box::new([0u32; 8]), Box::new([0u32; 8]));
    let place = |core: &FakeCore, x: &[u32; 8]| {
        core.addresses()
            .place(x.as_ptr() as *mut u8, core::mem::size_of_val(x));
        core.within(|| DevAddr::of_ptr(x.as_ptr().wrapping_add(3)))
    };
    let (one, two) = (FakeCore::new(), FakeCore::new());
    // the hosts' heap addresses differ, the device addresses do not
    assert_eq!(place(&one, &a), place(&two, &b));
}

#[test]
fn the_core_that_runs_the_code_answers_when_several_live() {
    let (a, b) = (Box::new([0u32; 4]), Box::new([0u32; 4]));
    let (one, two) = (FakeCore::new(), FakeCore::new());
    one.addresses().place(a.as_ptr() as *mut u8, 16);
    // the second core is the newest, but `within` asks the first
    assert_eq!(
        one.within(|| DevAddr::of_ptr(a.as_ptr())).get(),
        0x4000_0000
    );
    two.addresses().place(b.as_ptr() as *mut u8, 16);
    drop(two);
    assert_eq!(DevAddr::of_ptr(a.as_ptr()).get(), 0x4000_0000);
}

#[test]
#[should_panic(expected = "is in no mapped range")]
fn a_pointer_nobody_placed_panics() {
    let _core = FakeCore::new();
    let stray = Box::new(0u32);
    DevAddr::of_ptr(&*stray as *const u32);
}
