//! The owner `Machines` itself: what `start` and `start_in` do (the image table is bound into `DKRT_MF_TAB`, or the file is refused; the state is made where it lives, over
//! whatever the slot held), and what a new owner holds (nothing collected, the gate closed, no action armed, nothing parked).
mod owner;
use core::mem::MaybeUninit;
use dkrt_sdk::E_NO_REGISTRY;
use dkrt_svc_machines::machine_list::image_table::{self, w, DKRT_MF_TAB};
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_rows::rows_info::w as r;
use dkrt_test_support::{start_boxed, start_in_as_service, FakeCore, OwnerBox};

/// `rows_info` of an image with a registry of rows from type 7.
fn table(device: u32) -> Vec<u32> {
    let mut t = vec![0u32; r::WORDS];
    t[r::DEVICE] = device;
    t[r::M_ROWS] = 0x4200_0000;
    t[r::LIST_STOCK] = 0x4700_0000;
    t[r::M_ROW_SIZE] = 64;
    t[r::O_LONG] = 0;
    t[r::O_SHORT] = 4;
    t[r::O_F0] = 8;
    t[r::O_CLONE] = 44;
    t[r::O_POS] = 48;
    t[r::O_OWN] = 52;
    t[r::O_NAME] = 56;
    t[r::O_SNAME] = 60;
    t[r::M_FIRST] = 7;
    t[r::M_DYN0] = 7;
    t[r::M_DYN_N] = 8;
    t[r::READER_REAL] = 0x4000_2000;
    // the machines' parameter rows: the table the service opens in `start_in`
    t[r::P_DYN0] = 100;
    t[r::P_DYN_N] = 4;
    t[r::PF_SIZE] = 60;
    t
}

fn core_with(words: Option<Vec<u32>>, device: u32) -> FakeCore {
    let mut c = FakeCore::new();
    c.device = device;
    if let Some(t) = words {
        c.set_rows_info(t);
        c.place_param_blocks(dkrt_svc_rows::image_tables);
    }
    c
}

/// What a fresh owner shows from outside.
fn assert_initial(m: &mut Machines) {
    let ph = m.builder().placeholder();
    assert!(!ph.is_null());
    assert_eq!(m.builder().build().nm, 0);
    assert!(m.builder().args().is_none());
    assert_eq!(m.clicks().pending().callback, 0);
    let p = m.parking();
    assert_eq!(
        (p.missing_rows(), p.tries(), p.logged(), p.busy_passes()),
        (0, 0, 0, 0)
    );
    assert!(m.applied().codes().is_empty());
    assert_eq!(m.applied().native_seen(), 0);
}

#[test]
fn a_new_owner_has_nothing_collected_queued_or_parked() {
    let mut m = Box::new(owner::owner());
    assert_initial(&mut m);
}

/// Start in place, in a box that keeps its address (the rows point into the state): the way `init` and the test driver start it.
fn started(core: &FakeCore) -> Result<OwnerBox<Machines>, dkrt_abi::provider::Status> {
    start_boxed::<Machines>(core)
}

#[test]
fn it_does_not_leave_with_its_last_machine_since_it_keeps_the_missing_ones_silent() {
    let _t = dkrt_test_support::contract::locked();
    let core = core_with(Some(table(2)), 2);
    let owner = started(&core).expect("starts");
    assert!(!dkrt_abi::provider::Provider::can_leave(&*owner, &core));
}

#[test]
fn start_refuses_an_image_without_a_usable_table_and_binds_a_good_one() {
    let _t = dkrt_test_support::contract::locked();
    // no table, another device's table, no machine rows
    let mut no_rows = table(2);
    no_rows[r::M_ROWS] = 0;
    for core in [
        core_with(None, 2),
        core_with(Some(table(1)), 2),
        core_with(Some(no_rows), 2),
    ] {
        assert!(matches!(started(&core), Err(E_NO_REGISTRY)));
        let mut slot = MaybeUninit::<Machines>::uninit();
        assert_eq!(
            start_in_as_service::<Machines>(&core, &mut slot),
            Err(E_NO_REGISTRY)
        );
    }
    let core = core_with(Some(table(2)), 2);
    let mut owner = started(&core).expect("starts");
    assert_initial(&mut owner);
    // SAFETY: the test holds the turn; nothing else reads the table
    let bound = unsafe { *core::ptr::addr_of!(DKRT_MF_TAB) };
    assert_eq!(
        (
            bound[w::MAGIC],
            bound[w::DEVICE],
            bound[w::FIRST],
            bound[w::ROWS],
            bound[w::READER_REAL]
        ),
        (image_table::MAGIC, 2, 7, 0x4200_0000, 0x4000_2000),
        "the hooks' table has the registry words of the image"
    );
}

#[test]
fn start_in_makes_the_state_where_it_lives_over_whatever_the_slot_held() {
    let _t = dkrt_test_support::contract::locked();
    let core = core_with(Some(table(2)), 2);
    let mut slot = Box::new(MaybeUninit::<Machines>::uninit());
    // a slot that held a former owner's bytes
    // SAFETY: the slot is plain memory of the size of `Machines`
    unsafe { slot.as_mut_ptr().write_bytes(0xa5, 1) };
    assert_eq!(start_in_as_service::<Machines>(&core, &mut slot), Ok(()));
    // SAFETY: `start_in` made the state in place
    let m = unsafe { slot.assume_init_mut() };
    assert_initial(m);
    // the test owns the slot: it ends the placement itself, since the box is freed with no `stop`
    core.addresses().release(slot.as_mut_ptr() as *mut u8);
}

/// `start` finds a stock order and a registry that fit the list, and the list the getter's hook builds from them is the order with the rows by position (a gap row is not listed), as
/// many words as the types listed.
#[test]
fn start_binds_the_registry_the_getter_builds_the_list_from() {
    let _t = dkrt_test_support::contract::locked();
    let mut t = table(1);
    t[r::M_COUNT] = 3;
    t[r::M_ENTRIES] = 2;
    t[r::LIST_STOCK] = 0x4700_0000;
    t[r::M_ROW_SIZE] = 64;
    t[r::O_POS] = 48;
    let core = core_with(Some(t), 1);
    // seven stock types in order 0 .. 6; the rows: position 2, a gap row, the end; the two listed rows have a name
    for i in 0..7u32 {
        core.mem.borrow_mut().insert(0x4700_0000 + 4 * i, i);
    }
    core.mem.borrow_mut().insert(0x4800_0000, 0x5000_0000);
    for (k, p) in [2u32, 0xffff_ffff, 255].iter().enumerate() {
        core.mem
            .borrow_mut()
            .insert(0x4200_0000 + 64 * k as u32 + 48, *p);
        core.mem
            .borrow_mut()
            .insert(0x4200_0000 + 64 * k as u32 + 56, 0x4800_0000);
    }
    let _m = started(&core).unwrap();
    // SAFETY: the test holds the turn; nothing else reads the table
    let registry = unsafe { dkrt_svc_machines::machine_list::MachineList::bound() };
    let n = unsafe { registry.list(&core, 0x4900_0000) };
    let list: Vec<u32> = (0..n)
        .map(|i| core.mem.borrow()[&(0x4900_0000 + 4 * i)])
        .collect();
    assert_eq!(
        list,
        [0, 1, 7, 2, 3, 4, 5, 6, 9],
        "seven stock types and two listed rows"
    );
}

/// The page rows of a device that has them are the table `page_rows`: `start` opens it and writes no row (a reserved row holds the image's boot value, the gap row behind the last, until a
/// module fills it), and a device without the table starts with it closed.
#[test]
fn start_opens_the_page_table_and_leaves_the_rows_as_the_image_has_them() {
    use dkrt_svc_rows::rows_info::w as dw;
    let _t = dkrt_test_support::contract::locked();
    const ROWS: u32 = 0x60_0000;
    let mut rows_words = table(2);
    rows_words[dw::PG_ROWS] = ROWS;
    rows_words[dw::PG_ROW_SIZE] = 0x54;
    rows_words[dw::PG_DYN_N] = 2;
    rows_words[dw::PGO_NAME] = 0;
    rows_words[dw::PGO_TITLE] = 4;
    rows_words[dw::PGO_C] = 8;
    rows_words[dw::PGO_S] = 0x30;
    rows_words[dw::PGO_MACH] = 0x2c;
    rows_words[dw::PG_FREE] = 0x7fff_ffff;
    let core = core_with(Some(rows_words.clone()), 2);
    let owner = started(&core).expect("starts");
    assert_eq!(owner.reg().pages.capacity(), 2);
    assert_eq!(owner.reg().pages.used(&core), 0);
    assert!(
        core.calls().is_empty() && core.tables().writer().log().is_empty(),
        "no page row is written at the start"
    );
    // a device without page rows: the table is not in the image, the service starts with it closed
    let core = core_with(Some(table(2)), 2);
    let owner = started(&core).expect("starts");
    assert_eq!(owner.reg().pages.capacity(), 0);
}
