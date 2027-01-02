//! The service over a `FakeCore` and a `FakeFw`: the record checks, `apply` and `remove` of parameter rows and click actions, the native page
//! record and the capacity counts. The machine and page rows are written through `FwMem` (`wr`), so a host test reaches them: `tests/contract.rs` (the shared
//! service suite) loads and unloads whole modules and compares the rows; the tests here cover the single handlers.
mod declared;
mod owner;
use declared::Module;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::fw::Fw;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::mem::FwMem;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::{
    Consumer, ConsumerId, Describe, DspPart, Provider, Records, Status, Ticker,
};
use dkrt_abi::service::*;
use dkrt_sdk::records::*;
use dkrt_sdk::*;
use dkrt_svc_machines::controls::click_queue;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::module_report::module_info;
use dkrt_svc_machines::published::{self, types_of};
use dkrt_svc_machines::voices::Voices;
use dkrt_svc_rows::rows_info::w;
use dkrt_svc_rows::{RowTable, MACHINE};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{
    load_scratch, start_boxed, FakeCore, FakeFw, OwnerBox, ServiceCall, SERVICE_PACKAGE,
};
use std::sync::Mutex;
use std::vec::Vec;

/// The published view and the guard's words are cells outside the owner, one for the binary: the tests that write them take this lock.
static TEST_LOCK: Mutex<()> = Mutex::new(());

const P_FIRST: u32 = 100;
const P_DYN0: u32 = 200;
const SLOT_BASE: u32 = 10;
const OWNER: u8 = 3;
const BASE: u32 = 0x4000;

/// The words of `rows_info` that the parameter, action and native page parts read; no page rows (`PG_ROWS` 0).
fn table() -> Vec<u32> {
    let mut t = std::vec![0u32; w::WORDS];
    // the machine rows of core/rows (64 bytes: the descriptor fields, the clone, position, own_dsp and the two names), from type 0
    t[w::M_ROWS] = 0x30_0000;
    t[w::M_ROW_SIZE] = 64;
    t[w::O_LONG] = 0;
    t[w::O_SHORT] = 4;
    t[w::O_F0] = 8;
    t[w::O_CLONE] = 44;
    t[w::O_POS] = 48;
    t[w::O_OWN] = 52;
    t[w::O_NAME] = 56;
    t[w::O_SNAME] = 60;
    t[w::DEVICE] = dkrt_abi::profiles::DT2.id;
    t[w::LIST_STOCK] = 0x4700_0000;
    t[w::M_DYN_N] = 8;
    t[w::P_FIRST] = P_FIRST;
    t[w::P_DYN0] = P_DYN0;
    t[w::P_DYN_N] = 16;
    t[w::PG_DYN_N] = 4;
    t[w::KNOBS] = 8;
    t[w::SLOT_BASE] = SLOT_BASE;
    // the parameter table of the firmware (a fake: `FakeCore` keeps the words written there): rows of 0x40 bytes, the first three words are min, max and default
    t[w::P_TABLE] = P_TABLE;
    t[w::PF_SIZE] = 0x40;
    t[w::SPEC] = 0x100;
    t[w::SPEC + 1] = 0x101;
    t[w::SPEC + 2] = 0x102;
    t[w::P_ROWS] = 0x20000;
    t[w::P_ROW_SIZE] = 0x20;
    t[w::P_TEMPLATE_OFF] = 8;
    t
}

const P_TABLE: u32 = 0x10000;

/// The (min, max, default) words of the parameter table row `code`, as the writer left them.
fn row_words(core: &FakeCore, code: u32) -> [u32; 3] {
    let a = P_TABLE + code * 0x40;
    unsafe { [core.rd(a), core.rd(a + 4), core.rd(a + 8)] }
}

fn core() -> FakeCore {
    let mut c = FakeCore::new();
    c.set_rows_info(table());
    c.place_param_blocks(dkrt_svc_rows::image_tables);
    c.device = dkrt_abi::profiles::DT2.id;
    c
}

/// The machine-type table as the service opens it in its start: it is the one owner of who leases each machine row.
fn types(core: &FakeCore) -> RowTable {
    core.as_service(|| RowTable::open(core, dkrt_svc_rows::TYPES).unwrap())
}

/// Machine row `k` is leased to module record `owner` - 1 (0: it is given back), as a loaded module's `apply` and `remove` leave it.
fn own(core: &FakeCore, types: &RowTable, voices: &Voices, k: usize, owner: u8) {
    let at = types.first() + k as u32;
    if owner == 0 {
        types.release(core, at);
    } else {
        types
            .add_at(core, at, owner, at, &[0u8; 64])
            .expect("a free machine row");
    }
    voices.publish(core, types);
}

/// The first run-time machine type of the device the fake core stands for.
fn first_type() -> u32 {
    let device = core().device;
    dkrt_abi::profiles::ALL
        .iter()
        .find(|p| p.id == device)
        .unwrap()
        .dyn_type_first
}

fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// A parameter record: its index in the file, template, slot, range and default, with the long and the short name.
fn param(index: u32, slot: u32, min: i32, max: i32, def: u32, name: &str) -> (u32, Vec<u8>) {
    let mut b = std::vec![0u8; LEN_PARAM as usize - 8];
    put(&mut b, 0, index);
    put(&mut b, 4, 7);
    put(&mut b, 8, slot);
    put(&mut b, 12, min as u32);
    put(&mut b, 16, max as u32);
    put(&mut b, 20, def);
    b[24..24 + name.len()].copy_from_slice(name.as_bytes());
    b[56..56 + 2].copy_from_slice(b"PR");
    (KIND_PARAM, b)
}

/// A parameter record of the kind with the role: as `param`, with the range of knob units 0 to 127 and `role` (a `DK_ROW_*` value) after the texts.
fn param_with_role(index: u32, slot: u32, role: u32) -> (u32, Vec<u8>) {
    let (_, v1) = param(index, slot, 0, 127 * 256, 0, "SAMPLE");
    let mut b = std::vec![0u8; LEN_PARAM_V2 as usize - 8];
    b[..v1.len()].copy_from_slice(&v1);
    put(&mut b, 72, role);
    (KIND_PARAM_V2, b)
}

/// An action record: the parameter (index in the file) whose click runs the callback at image offset `off`.
fn action(pi: u32, off: u32) -> (u32, Vec<u8>) {
    let mut b = std::vec![0u8; LEN_ACTION as usize - 8];
    put(&mut b, 0, pi);
    put(&mut b, 4, off);
    (KIND_ACTION, b)
}

/// A native page record (version 1) of machine key `key` with callbacks at image offsets 2 and 4 and one value binding.
fn native(key: u32) -> (u32, Vec<u8>) {
    let mut b = std::vec![0u8; LEN_NATIVE_PAGE as usize - 8];
    put(&mut b, 0, 1);
    put(&mut b, 4, key);
    put(&mut b, 8, 2);
    put(&mut b, 12, 4);
    b[16..20].copy_from_slice(b"PAGE");
    put(&mut b, 40, 2); // binding 0: a literal value (kind 2) at position 0
    put(&mut b, 44, 9);
    (KIND_NATIVE_PAGE, b)
}

/// A `register` section: the header words, then each record as kind, whole length and body.
fn section(records: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut s = std::vec![0u8; 16];
    put(&mut s, 12, records.len() as u32);
    for (kind, body) in records {
        let mut r = std::vec![0u8; 8];
        put(&mut r, 0, dkrt_sdk::records::SERVICE_MACHINE);
        put(&mut r, 4, (*kind << 16) | (body.len() as u32 + 8));
        s.extend_from_slice(&r);
        s.extend_from_slice(body);
    }
    s
}

fn check_ctx(reg: &[u8]) -> CheckCtx {
    CheckCtx {
        reg: reg.as_ptr(),
        image_size: 0x100,
    }
}

fn run_check(core: &FakeCore, step: u32, reg: &[u8]) -> i32 {
    let run = |owner: &mut Machines| {
        Records::check(owner, core, step, &check_ctx(reg))
            .err()
            .unwrap_or(OK)
    };
    match started(core) {
        Ok(mut owner) => run(&mut owner),
        // an image with no registry has no table to open: the check answers before it reads one
        Err(_) => run(&mut owner::owner()),
    }
}

/// The owner started over `core` as the lifecycle starts it (`Provider::start_in`): it opens the tables of the parameter, machine-type and page rows.
fn started(core: &FakeCore) -> Result<OwnerBox<Machines>, Status> {
    let _lock = locked();
    start_boxed::<Machines>(core)
}

/// The consumer of module record `OWNER - 1` over section `reg`, loaded at `BASE`.
fn consumer(reg: &[u8]) -> Consumer<'_> {
    unsafe { Consumer::of_section(ConsumerId::new(OWNER), reg.as_ptr(), BASE, 0) }
}

/// `Provider::attach` of the owner over section `reg`: 0 or the refusal.
fn attach(owner: &mut Machines, core: &FakeCore, reg: &[u8]) -> i32 {
    Provider::attach(owner, core, &consumer(reg))
        .err()
        .unwrap_or(OK)
}

/// `Records::apply` of the owner for one record of `reg`: 0 or the refusal.
fn apply_record(owner: &mut Machines, core: &FakeCore, kind: u32, body: &[u8], reg: &[u8]) -> i32 {
    Records::apply(owner, core, kind, body, &consumer(reg))
        .err()
        .unwrap_or(OK)
}

/// Press and release of encoder `enc` on `VIEW`, with the page answering that `code` is under it.
fn click(
    owner: &mut Machines,
    core: &FakeCore,
    code: i32,
    track: u32,
    enc: u32,
) -> click_queue::Pending {
    let fw = FakeFw {
        param_code: code,
        track,
        ..FakeFw::default()
    };
    let event = |flags: u32| [0u32, 0, 0, 0, flags]; // the key code at +0xc, the flags at +0x10
    let mut press = event(click_queue::F_PRESS);
    let mut release = event(click_queue::F_RELEASE);
    // the owner of a test has no start, so it takes the click id of encoder 0 here (the Digitone II's)
    let first = 41;
    owner.clicks().bind_encoders(first);
    press[3] = first + enc;
    release[3] = first + enc;
    unsafe {
        // the view's track reference word (`view + 0x74`) is read before the page is asked: a block of words stands in for the view
        let view = [0u32; 0x40];
        let v = view.as_ptr() as *const u8;
        let clicks = owner.clicks();
        for ev in [&press, &release] {
            if let Some(enc) = clicks.key_click(v, ev.as_ptr() as *const u8) {
                let code = fw.param_code(v as usize, enc);
                clicks.queue_click(core, v, code, fw.view_track(0));
            }
        }
        owner.clicks().pending()
    }
}

#[test]
fn the_records_of_a_good_section_pass_every_check_step() {
    let core = core();
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 0, "LEVEL"),
        param(1, SLOT_BASE + 1, 4, 124, 64, "PAN"),
        action(1, 8),
    ]);
    for step in [
        check_step::COUNTS,
        check_step::ACTIONS,
        check_step::NATIVE,
        check_step::DEVICE,
        check_step::RECORDS,
        check_step::OWNERS,
        check_step::ROWS,
    ] {
        assert_eq!(run_check(&core, step, &reg), OK, "step {step}");
    }
}

#[test]
fn a_bad_action_a_bad_parameter_or_a_page_without_page_rows_is_refused() {
    let core = core();
    // an action for a parameter the file does not have, and two actions for one parameter
    let reg = section(&[param(0, SLOT_BASE, 0, 255, 0, "LEVEL"), action(1, 8)]);
    assert_eq!(run_check(&core, check_step::ACTIONS, &reg), E_FORMAT);
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 0, "LEVEL"),
        action(0, 8),
        action(0, 12),
    ]);
    // the rule of the validator (`record_rules::Acc`), which the COUNTS step runs
    assert_eq!(run_check(&core, check_step::COUNTS, &reg), E_FORMAT);
    // a callback outside the image
    let reg = section(&[param(0, SLOT_BASE, 0, 255, 0, "LEVEL"), action(0, 0x100)]);
    assert_eq!(run_check(&core, check_step::ACTIONS, &reg), E_FORMAT);
    // a slot below the first knob slot (the device's), a range upside down and an index out of order (the validator's, run by COUNTS)
    for (step, bad) in [
        (
            check_step::RECORDS,
            param(0, SLOT_BASE - 1, 0, 255, 0, "LEVEL"),
        ),
        (check_step::COUNTS, param(0, SLOT_BASE, 9, 1, 0, "LEVEL")),
        (check_step::COUNTS, param(2, SLOT_BASE, 0, 1, 0, "LEVEL")),
    ] {
        assert_eq!(run_check(&core, step, &section(&[bad])), E_FORMAT);
    }
    // pages need a device that has page rows (the table has none)
    let reg = section(&[(KIND_PAGE, std::vec![0u8; LEN_PAGE as usize - 8])]);
    assert_eq!(run_check(&core, check_step::DEVICE, &reg), E_FORMAT);
}

#[test]
fn a_table_with_more_rows_than_the_state_has_or_no_table_refuses_the_records_that_need_it() {
    let reg = section(&[param(0, SLOT_BASE, 0, 255, 17, "LEVEL")]);
    let mut core = FakeCore::new();
    // an image without `rows_info`: the section needs a registry, one without machine records does not
    assert_eq!(run_check(&core, check_step::COUNTS, &reg), E_NO_REGISTRY);
    assert_eq!(run_check(&core, check_step::COUNTS, &section(&[])), OK);
    assert_eq!(attach(&mut owner::owner(), &core, &reg), E_NO_REGISTRY);
    // a section with no machine record needs no registry
    assert_eq!(attach(&mut owner::owner(), &core, &section(&[])), OK);
    // a table that fits
    core.set_rows_info(table());
    core.place_param_blocks(dkrt_svc_rows::image_tables);
    assert_eq!(run_check(&core, check_step::COUNTS, &reg), OK);
    // a table that says more parameter rows than the state has
    let mut inf = table();
    inf[w::P_DYN_N] = limits::PARAM_ROWS as u32 + 1;
    core.set_rows_info(inf);
    assert_eq!(run_check(&core, check_step::COUNTS, &reg), E_NO_REGISTRY);
}

/// A sample-slot row loaded from a file keeps its slot feel (finding 201 section 1, class X3 with a word scale of 256: a step of one slot per 4 counts after the dead zone of two events): the role is in the record, not guessed from the
/// stock row the record copies (a slot copies the encoder row). A record of the first kind has no role and takes the one its template names.
#[test]
fn a_slot_row_loaded_from_a_file_turns_like_a_sample_slot() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let turn_of = |rec: (u32, Vec<u8>)| {
        let core = core();
        let mut owner = started(&core).expect("the owner starts");
        assert_eq!(attach(&mut owner, &core, &section(&[rec])), OK);
        let mut value = 0;
        (0..8)
            .map(|_| {
                let next =
                    unsafe { owner.row_turn(&core, P_DYN0, 0, (4, false), (value, None), 0) }
                        .unwrap();
                let step = next - value;
                value = next;
                step
            })
            .collect::<Vec<i32>>()
    };
    assert_eq!(
        turn_of(param_with_role(0, SLOT_BASE, 6)),
        [0, 0, 256, 0, 0, 0, 0, 256]
    );
    let (_, old) = param(0, SLOT_BASE, 0, 127 * 256, 0, "OLD");
    assert_ne!(turn_of((KIND_PARAM, old)), [0, 0, 256, 0, 0, 0, 0, 256]);
}

#[test]
fn apply_fills_the_parameter_rows_and_arms_the_click_and_remove_gives_them_back() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 17, "LEVEL"),
        param(1, SLOT_BASE + 1, 4, 124, 64, "PAN"),
        action(1, 8),
    ]);
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    // the parameters sit in the first free rows, with their ranges and the owner
    assert_eq!(row_words(&core, P_DYN0), [0, 255, 17]);
    assert_eq!(row_words(&core, P_DYN0 + 1), [4, 124, 64]);
    assert_eq!(
        owner.reg().params.consumers::<_, 3>(&core),
        [OWNER, OWNER, 0]
    );
    // the first parameter has no action: the stock click, nothing is queued
    assert_eq!(
        owner.reg().params.consumers::<_, 3>(&core),
        [OWNER, OWNER, 0]
    );
    assert_eq!(click(&mut owner, &core, P_DYN0 as i32, 6, 1).callback, 0);
    // a click on the second parameter queues the callback at the module's load address plus its image offset
    let p = click(&mut owner, &core, (P_DYN0 + 1) as i32, 6, 0);
    assert_eq!((p.callback, p.track, p.code), (BASE + 8, 6, P_DYN0 + 1));
    // remove: the rows are free, the action is disarmed and the queued click of the unloaded module is dropped
    core.calls.borrow_mut().clear();
    Provider::detach(&mut *owner, &core, ConsumerId::new(OWNER));
    // the lifecycle vacates the stopped module's rows after its detach
    core.tables().vacate(PackageId(OWNER - 1), false);
    assert_eq!(owner.reg().params.consumers::<_, 3>(&core), [0, 0, 0]);
    assert_eq!(
        (row_words(&core, P_DYN0), row_words(&core, P_DYN0 + 1)),
        ([0, 0, 0], [0, 0, 0]),
        "both parameter rows are written back as gap rows"
    );
    assert_eq!(owner.clicks().pending().callback, 0);
    let p = click(&mut owner, &core, (P_DYN0 + 1) as i32, 6, 2);
    assert_eq!(p.callback, 0, "no action is armed any more");
}

#[test]
fn attach_gives_a_parameter_its_glyph_over_its_range_and_detach_takes_it_back() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 17, "LEVEL"),
        param(1, SLOT_BASE + 1, 4, 124, 64, "PAN"),
    ]);
    let mut args = dkrt_svc_machines::declared::ApplyArgs {
        click: [0; 32],
        native: [0; 8],
        glyph: [0; limits::PARAM_ROWS],
        tune: [0; limits::PARAM_ROWS],
        bound: [(0, 0); limits::PARAM_ROWS],
        no_lfo: [false; limits::PARAM_ROWS],
        options: [(0, 0); limits::PARAM_ROWS],
        depends: [(0, 0); limits::PARAM_ROWS],
    };
    args.glyph[1] = 0x7000; // the second record of the file
    owner.open_collection().set_args_for_test(args);
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    let g = owner.glyphs();
    assert_eq!(
        g.find(P_DYN0),
        None,
        "the first parameter has none: the stock knob"
    );
    let e = g
        .find(P_DYN0 + 1)
        .expect("the second parameter has a glyph");
    assert_eq!((e.glyph, e.min, e.max), (0x7000, 4, 124));
    // the module goes: no entry may point into its image
    Provider::detach(&mut *owner, &core, ConsumerId::new(OWNER));
    assert!(owner.glyphs().is_empty());
}

#[test]
fn a_native_page_record_registers_its_page_in_the_owner_and_other_kinds_do_nothing() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    owner.set_first_reserved(0x10);
    // the key of the machine is a pinned type number of the run-time range
    let (kind, body) = native(0x12);
    let reg = section(&[(kind, body.clone())]);
    assert_eq!(apply_record(&mut owner, &core, KIND_PARAM, &body, &reg), OK);
    assert!(
        !owner.pages().armed(),
        "a kind of another service or a parameter record registers nothing"
    );
    assert_eq!(
        apply_record(&mut owner, &core, KIND_NATIVE_PAGE, &body, &reg),
        OK
    );
    // version 1: the one page appended to the machine's ordinary pages, its callbacks at the file's image offsets, no argument
    let page = owner.pages().page(0x12, 1).expect("page 1 of type 0x12");
    assert_eq!(
        (page.draw(), page.input(), page.arg(), page.flags()),
        (BASE + 2, BASE + 4, None, 0)
    );
    assert_eq!(page.title(), b"PAGE");
    assert_eq!(
        page.bindings()[0],
        [2, 9, 0],
        "binding 0: a literal value (kind 2)"
    );
    assert_eq!(owner.pages().page_count(0x12, 3), 4);
    // the same record again is refused by the table, and nothing changes
    assert_eq!(
        apply_record(&mut owner, &core, KIND_NATIVE_PAGE, &body, &reg),
        E_FORMAT
    );
    // a body shorter than the record's is no record
    assert_eq!(
        apply_record(
            &mut owner,
            &core,
            KIND_NATIVE_PAGE,
            &body[..body.len() - 4],
            &reg
        ),
        E_FORMAT
    );
    // an image without the table `machines_info` does not matter to a native page any more: no call of the image is made
    assert!(core
        .calls()
        .iter()
        .all(|c| !matches!(c, ServiceCall::Fw { .. })));
}

#[test]
fn the_ui_pass_with_no_click_queued_runs_nothing() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut core = FakeCore::new();
    let mut owner = Box::new(owner::owner());
    core.place(&mut *owner);
    core.set_rows_info(table());
    // no click is queued: the pass in any phase runs nothing
    Ticker::tick(&mut *owner, &core, tick_phase::LAST);
}

#[test]
fn the_machine_types_of_a_module_are_its_machine_rows_in_type_order() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let types = types(&core);
    own(&core, &types, &Voices::new(), 1, 4);
    own(&core, &types, &Voices::new(), 5, 4);
    own(&core, &types, &Voices::new(), 2, 9);
    let mut out = [0u8; limits::MACHINE_ROWS];
    let first = first_type() as u8;
    assert_eq!(types_of(&core, &types, 4, &mut out), 2);
    assert_eq!(&out[..2], [first + 1, first + 5]);
    assert_eq!(types_of(&core, &types, 7, &mut out), 0);
}

#[test]
fn the_machines_of_a_module_are_its_rows_its_types_and_the_guard_counts_for_them() {
    // TEST_LOCK first (this file's statics, as its neighbours), then the contract lock (the service row statics)
    let _tl = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lock = dkrt_test_support::contract::locked();
    let core = core();
    let types = types(&core);
    published::reset();
    let mut voices = Voices::new();
    let first = first_type();
    // module record 1 (owner 2) has a machine row (type first + 3) and a voice row of another type (a DSP-only machine) and one of the type of its machine row
    own(&core, &types, &voices, 3, 2);
    owner::seed(voices.rows_mut(), |v| {
        for (k, t) in [(0usize, first + 3), (1, 0x1e)] {
            v.row_owner[k] = 2;
            v.row_type[k] = t;
        }
        v.mod_rows[1] = 0b11;
    });
    voices.publish(&core, &types);
    let m = dkrt_svc_machines::module_report::module_info(&core, 2);
    assert_eq!(
        (m.rows, m.nt, m.types[0], m.types[1]),
        (0b11, 2, first as u8 + 3, 0x1e),
        "the machine row's type, then the voice row's type that no machine row names (the shared type once)"
    );
    // a module with neither
    assert_eq!(
        dkrt_svc_machines::module_report::module_info(&core, 5),
        Default::default()
    );
    // the guard's counts of its types
    let mut w = [0u32; dkrt_sdk::fault::DIAG_WORDS];
    w[17] = 3 | 1 << 24;
    w[18] = 0x1e;
    w[23] = 0x1e;
    DspPart::diag(&mut owner::owner(), &core, &w);
    let m = dkrt_svc_machines::module_report::module_info(&core, 2);
    assert_eq!((m.faults, m.guard_off), (3, 1));
    // at most 8 types
    owner::seed(voices.rows_mut(), |v| {
        for k in 0..8 {
            v.row_owner[k] = 2;
            v.row_type[k] = 0x40 + k as u32;
        }
    });
    voices.publish(&core, &types);
    assert_eq!(
        dkrt_svc_machines::module_report::module_info(&core, 2).nt,
        8
    );
    published::reset();
}

/// The five describe words of a module (what the MODULES reply carries for the machines service): the voice rows, the guard's faults, `nt` with the guard-off flag in bit 8, the
/// types 0 to 3 and the types 4 to 7 (type `i` in byte `i % 4`, least significant first); none for a module with nothing.
#[test]
fn the_describe_words_of_a_module_are_its_rows_faults_types_and_guard_flag() {
    use dkrt_abi::provider::WordSink;
    let _lock = locked();
    let core = core();
    let types = types(&core);
    published::reset();
    let mut voices = Voices::new();
    let first = first_type();
    let words = |who: u8| {
        let mut buf = [0u32; 8];
        let mut sink = WordSink::new(&mut buf);
        <Machines as Describe<FakeCore>>::describe(&core, ConsumerId::new(who), &mut sink);
        sink.words().to_vec()
    };
    assert_eq!(words(2), Vec::<u32>::new(), "nothing loaded: no word");
    // module record 1 (owner 2): a machine row (type first + 3), a voice row of another type and one of the machine row's type
    own(&core, &types, &voices, 3, 2);
    owner::seed(voices.rows_mut(), |v| {
        for (k, t) in [(0usize, first + 3), (1, 0x1e)] {
            v.row_owner[k] = 2;
            v.row_type[k] = t;
        }
        v.mod_rows[1] = 0b11;
    });
    voices.publish(&core, &types);
    assert_eq!(
        words(2),
        std::vec![0b11, 0, 2, (first + 3) | 0x1e << 8, 0],
        "rows, no fault, two types and the guard on, the types packed from the low byte"
    );
    // the guard counted 3 faults on the type 0x1e and switched it off
    let mut g = [0u32; dkrt_sdk::fault::DIAG_WORDS];
    g[17] = 3 | 1 << 24;
    g[18] = 0x1e;
    g[23] = 0x1e;
    DspPart::diag(&mut owner::owner(), &core, &g);
    assert_eq!(
        words(2),
        std::vec![0b11, 3, 2 | 1 << 8, (first + 3) | 0x1e << 8, 0]
    );
    // eight types (the machine row's, then seven voice rows'): the second word holds types 4 to 7
    owner::seed(voices.rows_mut(), |v| {
        for k in 0..8 {
            v.row_owner[k] = 2;
            v.row_type[k] = 0x40 + k as u32;
        }
    });
    voices.publish(&core, &types);
    let w = words(2);
    assert_eq!(
        (w[2] & 0xff, w[3], w[4]),
        (
            8,
            u32::from_le_bytes([first as u8 + 3, 0x40, 0x41, 0x42]),
            u32::from_le_bytes([0x43, 0x44, 0x45, 0x46])
        )
    );
    // another module and a record past the table have none
    assert_eq!(words(5), Vec::<u32>::new());
    assert_eq!(words(200), Vec::<u32>::new());
    published::reset();
}

/// A stopped service leaves no row pointing into its memory (docs/plans/extensibility.md decision H): the parameter rows hold the table's vacant row, whose words are the image's.
#[test]
fn the_parameter_rows_of_a_stopped_service_hold_the_vacant_row_and_point_nowhere_into_it() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut core = core();
    // the recipe of the row names the two strings (words 3 and 4), as the devices' does
    let mut inf = table();
    inf[w::SPEC + 3] = 0x103;
    inf[w::SPEC + 4] = 0x104;
    core.set_rows_info(inf);
    let mut owner = started(&core).expect("the owner starts");
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 17, "LEVEL"),
        param(1, SLOT_BASE + 1, 4, 124, 64, "PAN"),
    ]);
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    let strings = DevAddr::of_ptr(core::ptr::addr_of!(owner.reg().s)).get();
    let state = strings..strings + core::mem::size_of_val(&owner.reg().s) as u32;
    let table = |core: &FakeCore| {
        let t = core.tables();
        let d = *t
            .tables()
            .table(dkrt_abi::provider::name_hash(MACHINE))
            .unwrap()
            .desc();
        (d, t.writer().words_in(&d, state.clone()))
    };
    assert_eq!(
        table(&core).1,
        8,
        "two rows, each with the name and the short name of the service's buffers, in the table row and in the registry row of core/rows"
    );
    // the service stops: its rows are rewritten at once, whatever the grace
    core.tables().vacate(SERVICE_PACKAGE, true);
    assert_eq!(table(&core).1, 0, "no row points into the service");
    assert_eq!(
        (row_words(&core, P_DYN0), row_words(&core, P_DYN0 + 1)),
        ([0, 0, 0], [0, 0, 0]),
        "the vacant row of the block"
    );
}

/// A module refused on its second parameter: the first row is written when the refusal comes (`fill_rows` has no undo of its own), and the loader's `remove` after a refused attach
/// (`attach_inner`: `remove_with`, which calls `detach` on every row) is what gives it back. Row 0 holds a good parameter, row 1 names a role with no feel data on the device.
#[test]
fn a_module_refused_on_its_second_parameter_leaves_no_rows_owned_after_the_detach_the_loader_makes()
{
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 17, "LEVEL"),
        param_with_role(1, SLOT_BASE + 1, 99),
    ]);
    assert_eq!(attach(&mut owner, &core, &reg), E_FORMAT);
    assert_eq!(
        owner.reg().params.consumers::<_, 2>(&core),
        [OWNER, 0],
        "the refusal itself leaves the earlier row owned: the loader's detach is what frees it"
    );
    Provider::detach(&mut *owner, &core, ConsumerId::new(OWNER));
    core.tables().vacate(PackageId(OWNER - 1), false);
    assert_eq!(owner.reg().params.consumers::<_, 2>(&core), [0, 0]);
    assert_eq!(row_words(&core, P_DYN0), [0, 0, 0]);
}

#[test]
fn apply_refuses_a_machine_without_a_run_time_type_number_instead_of_indexing_the_rows() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut inf = table();
    inf[w::M_FIRST] = 7;
    inf[w::M_DYN0] = 16;
    inf[w::M_DYN_N] = 8;
    let mut core = core();
    core.set_rows_info(inf);
    let mut owner = started(&core).expect("the owner starts");
    // a machine key that `assign` has no number for (nothing was planned for the module being loaded: the boot index is not the module's), and a pinned number below the range
    for key in [0x1100u32, 0x5] {
        let mut b = std::vec![0u8; LEN_MACHINE as usize - 8];
        put(&mut b, 0, key);
        put(&mut b, 4, 0);
        put(&mut b, 8, 255);
        let reg = section(&[param(0, SLOT_BASE, 0, 255, 0, "LEVEL"), (KIND_MACHINE, b)]);
        assert_eq!(
            attach(&mut owner, &core, &reg),
            E_TYPE_RANGE,
            "key {key:#x}"
        );
        assert_eq!(
            owner.reg().params.consumers::<_, 2>(&core),
            [0, 0],
            "nothing was written"
        );
    }
}

/// `Describe` runs on the MODULES command handler's task and can be preempted by the task that frees a module's rows. At each point where a task switch can fall in (each time the
/// interrupt mask is given back), the module's entry is the state before or the state after the change, never a mix of the machine row of one and the voice rows of the other.
#[test]
fn module_info_is_one_state_when_the_rows_change_between_its_reads() {
    let _tl = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lock = dkrt_test_support::contract::locked();
    let first = first_type();
    let before = |core: &FakeCore| {
        published::reset();
        let mut voices = Voices::new();
        own(core, &types(core), &voices, 3, 2);
        owner::seed(voices.rows_mut(), |v| {
            v.row_owner[0] = 2;
            v.row_type[0] = 0x1e;
            v.mod_rows[1] = 0b1;
        });
        voices.publish(core, &types(core));
    };
    // the module's machine row and voice row go away together (the table of a core that never leased the row: it is free)
    let after = || {
        let core = core();
        let types = types(&core);
        Voices::new().publish(&core, &types);
    };
    let mut seen = 0;
    for at in 1..=6 {
        let core = core();
        before(&core);
        let m = module_info(&core, 2);
        assert_eq!(
            (m.rows, m.nt, m.types[0], m.types[1]),
            (0b1, 2, first as u8 + 3, 0x1e),
            "the state before"
        );
        core.host.interrupt_at_restore(at, after);
        let m = module_info(&core, 2);
        let got = (m.rows, m.nt);
        assert!(
            got == (0b1, 2) || got == (0, 0),
            "restore {at}: rows {:#x} with {} types is a mix of the two states",
            got.0,
            got.1
        );
        seen += 1;
        published::reset();
    }
    assert_eq!(seen, 6);
}

/// `published::reset` is the host tests' return to the start: the MODULES view published before it is gone, so a later `Describe` does not answer with the rows of the run
/// before.
#[test]
fn reset_forgets_the_published_machines_of_a_module() {
    let _tl = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lock = dkrt_test_support::contract::locked();
    let core = core();
    let types = types(&core);
    published::reset();
    let mut voices = Voices::new();
    own(&core, &types, &voices, 3, 2);
    owner::seed(voices.rows_mut(), |v| {
        v.row_owner[0] = 2;
        v.row_type[0] = 0x1e;
        v.mod_rows[1] = 0b1;
    });
    voices.publish(&core, &types);
    assert_eq!(module_info(&core, 2).rows, 0b1, "published");
    published::reset();
    let m = module_info(&core, 2);
    assert_eq!((m.rows, m.nt), (0, 0), "reset forgot the published entry");
}

/// The two additive features of the turn through the owner: the bound a module declared (read by `attach` from the commit's arguments), the turn scale of the page that is drawn
/// (its statuses and the log of a refusal, the reset by the next draw) and the end of both with the module.
#[test]
fn a_page_scales_its_rows_and_the_scale_and_bound_end_with_the_module() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    let reg = section(&[
        param(0, SLOT_BASE, 0, 127 * 256, 0, "START"),
        param(1, SLOT_BASE + 1, 0, 127 * 256, 127, "END"),
    ]);
    let mut args = dkrt_svc_machines::declared::ApplyArgs {
        click: [0; 32],
        native: [0; 8],
        glyph: [0; limits::PARAM_ROWS],
        tune: [0; limits::PARAM_ROWS],
        bound: [(0, 0); limits::PARAM_ROWS],
        no_lfo: [false; limits::PARAM_ROWS],
        options: [(0, 0); limits::PARAM_ROWS],
        depends: [(0, 0); limits::PARAM_ROWS],
    };
    args.bound[0] = (2, 16);
    owner.open_collection().set_args_for_test(args);
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    let turn = |owner: &mut Machines, code: u32, enc: u32, counts: i32, now: i32, partner: i32| unsafe {
        // the knob at rest swallows the first counts: settle it with one event
        let _ = owner.row_turn(&core, code, enc, (8, false), (now, Some(partner)), 0);
        owner.row_turn(&core, code, enc, (counts, false), (now, Some(partner)), 0)
    };
    // a scale out of 1 ..= 256, or for an encoder out of the page: refused and logged
    for (slot, raw) in [(8, 16), (0, 0), (0, 257)] {
        assert_eq!(
            unsafe { owner.set_page_turn_scale(&core, slot, raw) },
            dkrt_svc_machines::controls::knob_turns::E_ARG
        );
    }
    let refused = core
        .calls
        .borrow()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind, .. } if *kind == logk::PARAM_REFUSED))
        .count();
    assert_eq!(refused, 3, "every refusal is logged");
    // START's encoder steps 16 words; END's, which the page did not scale, a unit
    assert_eq!(unsafe { owner.set_page_turn_scale(&core, 0, 16) }, 0);
    assert_eq!(
        turn(&mut owner, P_DYN0, 0, 3, 0x1005, 0x7f00),
        Some(0x1005 + 16)
    );
    assert_eq!(
        turn(&mut owner, P_DYN0 + 1, 7, 3, 0x7005, 0x1000),
        Some(0x7005 + 256)
    );
    // the page draws again: its scales are the default until it sets them
    owner.clear_page_scales();
    assert_eq!(
        turn(&mut owner, P_DYN0, 0, 3, 0x1005, 0x7f00),
        Some(0x1005 + 256)
    );
    // the bound: START stops 16 below END, END above START; the partner's code is the other row
    assert_eq!(
        unsafe { owner.row_partner(&core, P_DYN0) },
        Some(P_DYN0 + 1)
    );
    assert_eq!(
        unsafe { owner.row_partner(&core, P_DYN0 + 1) },
        Some(P_DYN0)
    );
    assert_eq!(turn(&mut owner, P_DYN0, 0, 3, 0x0ff5, 0x1010), Some(0x1000));
    // the module unloads: the bound is gone at once, and a module that comes back into the rows (one that declares none) steps by the default
    Provider::detach(&mut *owner, &core, ConsumerId::new(OWNER));
    core.tables().vacate(PackageId(OWNER - 1), false);
    assert_eq!(unsafe { owner.row_partner(&core, P_DYN0) }, None);
    owner
        .open_collection()
        .set_args_for_test(dkrt_svc_machines::declared::ApplyArgs {
            click: [0; 32],
            native: [0; 8],
            glyph: [0; limits::PARAM_ROWS],
            tune: [0; limits::PARAM_ROWS],
            bound: [(0, 0); limits::PARAM_ROWS],
            no_lfo: [false; limits::PARAM_ROWS],
            options: [(0, 0); limits::PARAM_ROWS],
            depends: [(0, 0); limits::PARAM_ROWS],
        });
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    // the machine page draws again before it is turned
    owner.clear_page_scales();
    assert_eq!(
        turn(&mut owner, P_DYN0, 0, 3, 0x1005, 0x1010),
        Some(0x1005 + 256)
    );
}

/// Every knob a module declares is offered by the stock LFO destination list (finding 237): the list keeps a row whose word +0x24 covers the LFO's mask, and the stock
/// default-glyph row (DT2) and on/off row (DN2) hold 0 there. The word the row takes is the device's fader row's, whatever template the knob copies.
#[test]
fn a_machine_knob_of_every_kind_takes_the_lfo_destination_word_of_the_device() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // (device, row size, the destination word of the stock rows the six knob kinds copy: encoder, fader, pan, onoff, tune, play)
    let devices: [(u32, u32, [u32; 6], u32); 3] = [
        (
            dkrt_abi::profiles::DT2.id,
            0x3c,
            [0, 0x1e00, 0x1e00, 0x1e00, 0x1e00, 0x1e00],
            0x1e00,
        ),
        (
            dkrt_abi::profiles::DN2.id,
            0x3c,
            [0x1e00, 0x1e00, 0x1e00, 0, 0x1e00, 0x1e00],
            0x1e00,
        ),
        (dkrt_abi::profiles::ST.id, 0x34, [0xe00; 6], 0xe00),
    ];
    for (device, size, stock, want) in devices {
        let mut t = table();
        t[w::DEVICE] = device;
        t[w::PF_SIZE] = size;
        t[w::SPEC + 9] = 0x24;
        // the stock template rows (codes 20 .. 25), then one knob of each kind in order
        for i in 0..6 {
            t[w::P_TPL + i] = 20 + i as u32;
        }
        let mut core = FakeCore::new();
        core.set_rows_info(t);
        core.place_param_blocks(dkrt_svc_rows::image_tables);
        core.device = device;
        for (i, word) in stock.iter().enumerate() {
            unsafe { core.wr(P_TABLE + (20 + i as u32) * size + 0x24, *word) };
        }
        let mut owner = started(&core).expect("the owner starts");
        let kinds = [0usize, 1, 2, 3, 4, 5];
        let records: Vec<(u32, Vec<u8>)> = kinds
            .iter()
            .enumerate()
            .map(|(k, kind)| {
                let (id, mut body) = param(k as u32, SLOT_BASE + k as u32, 0, 127 * 256, 0, "K");
                put(&mut body, 4, 20 + *kind as u32);
                (id, body)
            })
            .collect();
        // one declared knob says no (`DK_PARAM_NO_LFO`): no LFO's mask covers its word
        const NO: u32 = 1;
        let mut args = dkrt_svc_machines::declared::ApplyArgs {
            click: [0; 32],
            native: [0; 8],
            glyph: [0; limits::PARAM_ROWS],
            tune: [0; limits::PARAM_ROWS],
            bound: [(0, 0); limits::PARAM_ROWS],
            no_lfo: [false; limits::PARAM_ROWS],
            options: [(0, 0); limits::PARAM_ROWS],
            depends: [(0, 0); limits::PARAM_ROWS],
        };
        args.no_lfo[NO as usize] = true;
        owner.open_collection().set_args_for_test(args);
        assert_eq!(attach(&mut owner, &core, &section(&records)), OK);
        for k in 0..kinds.len() as u32 {
            let at = P_TABLE + (P_DYN0 + k) * size + 0x24;
            assert_eq!(
                unsafe { core.rd(at) },
                if k == NO { 0 } else { want },
                "device {device}, knob kind {}",
                kinds[k as usize]
            );
        }
    }
}

/// One module loads at a time, so a fill that is refused halfway empties the collection of that module alone: what the modules before it hold stays.
#[test]
fn a_module_refused_halfway_through_its_fill_leaves_the_rows_of_other_modules() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let core = core();
    let mut owner = started(&core).expect("the owner starts");
    let types = types(&core);
    let reg = section(&[
        param(0, SLOT_BASE, 0, 255, 17, "LEVEL"),
        param(1, SLOT_BASE + 1, 4, 124, 64, "PAN"),
    ]);
    assert_eq!(attach(&mut owner, &core, &reg), OK);
    own(&core, &types, owner.voices(), 0, OWNER);
    let held = || {
        (
            row_words(&core, P_DYN0),
            row_words(&core, P_DYN0 + 1),
            types.consumers::<_, { limits::MACHINE_ROWS }>(&core),
            types_of(&core, &types, OWNER, &mut [0u8; 8]),
        )
    };
    let before = held();
    assert_eq!(before.3, 1, "the first module holds a machine row");

    // the header of the second module counts one machine and one parameter; its table declares two of each
    let mut module = Module::new();
    for name in ["A", "B"] {
        let m = module.machine(name, name);
        module.knob(m, "P", "P", 0);
    }
    let mut keys = KeysCopy::empty();
    (keys.machine_rows, keys.param_rows, keys.page_rows) = (1, 1, 1);
    keys.add_key(SERVICE_MACHINE, KIND_MACHINE, 0x00ab_cd00)
        .expect("a key");
    let bytes = Records::scratch_bytes(&*owner, &core, &keys);
    Records::begin(&mut *owner, &core, 0, &keys, load_scratch(bytes));
    core.declared.borrow_mut().insert(1, module.0.clone());
    let mut sink = RecordSink::measure();
    let mut ctx = ModuleCommitCtx::new(commit_phase::PREPARE, 0x1000, 0x4000, &keys, &mut sink);
    ctx.declared = module.0.counts();
    assert_eq!(
        Records::commit(&mut *owner, &core, 0, &ctx),
        Err(E_DECL_USES)
    );
    assert_eq!(held(), before, "after the refusal");
    // the loader takes the refused module down
    Provider::detach(&mut *owner, &core, ConsumerId::new(1));
    assert_eq!(held(), before, "after its teardown");
}
