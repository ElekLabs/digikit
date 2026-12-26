//! The state a reload of the service carries (`State` of the owner) over a `FakeCore`: the sticky map keeps the numbers, a row that reads MISSING is held again at the start of the
//! next copy and keeps its number away from a new machine, and bytes that do not parse leave the copy as a first start makes it.
use dkrt_abi::provider::State;
use dkrt_abi::service::SettleCtx;
use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
use dkrt_sdk::sel::MAP_N;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::type_numbers::carry::BYTES;
use dkrt_svc_rows::rows_info::w as r;
use dkrt_test_support::{start_boxed, FakeCore, OwnerBox, SettleBacking};

/// The stored key of the map.
const SETTING: &[u8] = b"machines.types";

const A: u32 = 0x00aa_00;
const B: u32 = 0x00bb_00;
/// The id and first run-time machine type of a device that has run-time machine types (the registry gives the numbers).
fn device() -> (u32, u32) {
    let p = dkrt_abi::profiles::ALL
        .iter()
        .find(|p| p.dyn_types > 0)
        .expect("a device with run-time machine types");
    (p.id, p.dyn_type_first)
}

fn first() -> u32 {
    device().1
}

/// `rows_info` of an image with eight reserved machine rows from the profile's first run-time type and four parameter rows.
fn table() -> Vec<u32> {
    let mut t = vec![0u32; r::WORDS];
    t[r::DEVICE] = device().0;
    t[r::M_ROWS] = 0x4200_0000;
    t[r::LIST_STOCK] = 0x4700_0000;
    t[r::M_ROW_SIZE] = 64;
    t[r::O_SHORT] = 4;
    t[r::O_F0] = 8;
    t[r::O_CLONE] = 44;
    t[r::O_POS] = 48;
    t[r::O_OWN] = 52;
    t[r::O_NAME] = 56;
    t[r::O_SNAME] = 60;
    t[r::M_FIRST] = first();
    t[r::M_DYN0] = first();
    t[r::M_DYN_N] = 8;
    t[r::READER_REAL] = 0x4000_2000;
    t[r::EMPTY] = 0x5000_0000;
    t[r::P_DYN0] = 100;
    t[r::P_DYN_N] = 4;
    t[r::PF_SIZE] = 60;
    t
}

/// A core with the image's tables whose run-time machine types start at `first()` (the device profile gives them).
fn core() -> FakeCore {
    let mut c = FakeCore::new();
    c.device = device().0;
    c.set_rows_info(table());
    c.place_param_blocks(dkrt_svc_rows::image_tables);
    c
}

fn started(core: &FakeCore) -> OwnerBox<Machines> {
    start_boxed::<Machines>(core).expect("starts")
}

fn selection(backing: &mut SettleBacking, keys: &[u32]) -> SettleCtx {
    let mut s = backing.ctx();
    s.count = 1;
    for k in keys {
        s.add_key(0, SERVICE_MACHINE, KIND_MACHINE, *k);
    }
    s
}

fn settle(owner: &mut Machines, core: &FakeCore, keys: &[u32]) {
    let mut backing = SettleBacking::new();
    dkrt_abi::provider::Provider::<FakeCore>::settle(owner, core, &selection(&mut backing, keys));
}

fn number(owner: &Machines, core: &FakeCore, key: u32) -> u32 {
    core.boot_index.set(0);
    owner.numbers().resolve(core, key)
}

fn export(owner: &mut Machines, core: &FakeCore) -> Vec<u8> {
    let mut out = vec![0u8; State::<FakeCore>::export_max(owner, core)];
    let n = State::<FakeCore>::export(owner, core, &mut out);
    out.truncate(n);
    out
}

/// A copy that numbered A and B, with the settings key it saved gone (a store that refused the write, or was erased): the carry is the only record of the numbers.
fn old_copy() -> (OwnerBox<Machines>, FakeCore) {
    let core = core();
    let mut owner = started(&core);
    settle(&mut owner, &core, &[A, B]);
    assert_eq!(
        (number(&owner, &core, A), number(&owner, &core, B)),
        (first(), first() + 1)
    );
    (owner, core)
}

fn reads_missing(core: &FakeCore, k: u32) -> bool {
    use dkrt_abi::mem::FwMem;
    let row = 0x4200_0000 + 64 * k;
    // SAFETY: the fake core reads its own memory
    unsafe { core.rd(row + 56) == 0x5000_0000 && core.rd(row + 52) == 1 }
}

#[test]
fn a_reload_keeps_every_number_even_when_the_settings_key_is_gone() {
    let _t = dkrt_test_support::contract::locked();
    let (mut old, old_core) = old_copy();
    let bytes = export(&mut old, &old_core);
    drop(old);
    assert_eq!(bytes.len(), BYTES);
    // the next copy: a new core without the settings key, the modules in another order
    let core = core();
    assert!(core.settings.borrow().iter().all(|(k, _)| k != SETTING));
    let mut owner = started(&core);
    State::<FakeCore>::import(&mut *owner, &core, Some(&bytes)).expect("takes the carry");
    settle(&mut owner, &core, &[B, A]);
    assert_eq!(
        (number(&owner, &core, A), number(&owner, &core, B)),
        (first(), first() + 1)
    );
    assert_eq!(owner.numbers().map_used(), 2);
    // the plan after it reads the settings key again, which the carried plan saved
    settle(&mut owner, &core, &[B, A]);
    assert_eq!(
        (number(&owner, &core, A), number(&owner, &core, B)),
        (first(), first() + 1)
    );
}

#[test]
fn a_number_that_reads_missing_stays_reserved_and_is_held_again_at_the_start() {
    let _t = dkrt_test_support::contract::locked();
    let (mut old, old_core) = old_copy();
    // A's module is down for the reload: its number reads MISSING. The carry that names row 0 (the last word, one bit for each row) holds the row, as the start of a copy does
    let mut held = export(&mut old, &old_core);
    *held.last_mut().expect("the carry has bytes") |= 1;
    State::<FakeCore>::import(&mut *old, &old_core, Some(&held)).expect("takes the carry");
    assert!(reads_missing(&old_core, 0));
    let bytes = export(&mut old, &old_core);
    drop(old);
    let core = core();
    let mut owner = started(&core);
    assert!(!reads_missing(&core, 0));
    State::<FakeCore>::import(&mut *owner, &core, Some(&bytes)).expect("takes the carry");
    assert!(
        reads_missing(&core, 0),
        "the row is held again before a module loads"
    );
    assert!(
        !reads_missing(&core, 1),
        "a row that read no MISSING stays free"
    );
    // a new machine C comes while A is not there: it takes the lowest number no entry references, not A's
    settle(&mut owner, &core, &[B, 0x00cc_00]);
    assert_eq!(number(&owner, &core, B), first() + 1);
    assert_eq!(
        number(&owner, &core, 0x00cc_00),
        first() + 2,
        "A's number is not given away"
    );
}

#[test]
fn a_carry_that_does_not_parse_or_is_absent_starts_as_a_first_start() {
    let _t = dkrt_test_support::contract::locked();
    let (mut old, old_core) = old_copy();
    let bytes = export(&mut old, &old_core);
    drop(old);
    let mut held_row = bytes.clone();
    // a row past the machine rows
    held_row[4 * MAP_N..].copy_from_slice(&(1u32 << 31).to_be_bytes());
    for refused in [
        Some(&bytes[..BYTES - 1]),
        Some(&held_row[..]),
        Some(&[][..]),
        None,
    ] {
        let core = core();
        let mut owner = started(&core);
        assert_eq!(
            State::<FakeCore>::import(&mut *owner, &core, refused),
            Ok(())
        );
        assert!(!reads_missing(&core, 0) && !reads_missing(&core, 1));
        // no map was taken: the plan numbers from the (empty) settings key as a boot does
        settle(&mut owner, &core, &[B]);
        assert_eq!(
            number(&owner, &core, B),
            first(),
            "B is the first machine of an empty map"
        );
        assert_eq!(owner.numbers().map_used(), 1);
    }
}
