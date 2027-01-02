//! The builder calls of the machines and their commit over a `FakeCore`: the collection, its refusals, the lowering to the records of the `register` section (the records the packer
//! wrote before builders, and `tests/fixtures/records/lowered.golden`, recorded before the collect moved into the services), and the two passes of `module_commit`.
mod declared;
mod owner;
use core::mem::size_of;
use declared::{collection, declare, declared, Module};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::{ConsumerId, Provider, Records};
use dkrt_abi::service::{commit_phase, ModuleCommitCtx, RecordSink};
use dkrt_sdk::records::{
    KIND_ACTION, KIND_MACHINE, KIND_NATIVE_PAGE, KIND_NATIVE_PAGE_V2, KIND_PARAM_V2, LEN_PARAM_V2,
    SERVICE_MACHINE,
};
use dkrt_sdk::*;
use dkrt_svc_machines::declared::*;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::native_words::NativeSlot;
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::contract::locked;
use dkrt_test_support::{load_scratch, start_boxed, FakeCore, OwnerBox};
use std::boxed::Box;
use std::vec::Vec;

/// `OpenCollection::begin` over a scratch block with room for every pool, as the loader lends one.
fn begin_pools(owner: &mut Machines, rec: usize) {
    let size = CollectionSize::pools();
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe {
        owner
            .open_collection()
            .begin(rec, &size, load_scratch(size.bytes()))
    }
}

const KNOB_PARAM: u32 = 0x8000_0000;
const DT2: Profile = Profile {
    device: 1,
    pages: false,
    slot_base: 0,
    clone_of: 0,
    level: 10,
    own_dsp: false,
    tune_code: 0xca,
    tune_slot: 0,
    level_code: 0xd1,
    level_knob: 7,
    nslots: 6,
    mirror: (25, 4, 2),
    slots: [1, 2, 4, 5, 6, 7, 0, 0],
    words: &[29, 30],
    tpl: [0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb],
};
const DN2: Profile = Profile {
    device: 2,
    pages: true,
    slot_base: 25,
    clone_of: 0,
    level: 10,
    own_dsp: true,
    tune_code: 0,
    tune_slot: 0,
    level_code: 0,
    level_knob: 0,
    nslots: 8,
    mirror: (25, 0, 0),
    slots: [1, 2, 4, 5, 6, 0, 3, 7],
    words: &[],
    tpl: [0xd5, 0xd7, 0x47, 0xdd, 0xee, 0xd5],
};
const KEY: u32 = 0x00ab_cd00;
const LATCHED: u16 = dkrt_sdk::declaration::PARAMETER_FLAG_LATCHED as u16;
const BIND_PARAM: u32 = dkrt_sdk::declaration::BIND_PARAM;
const BIND_LOCAL: u32 = dkrt_sdk::declaration::BIND_LOCAL;
const FREE: Free = Free {
    machine_rows: 8,
    param_rows: 16,
    page_rows: 8,
    lists: 4,
};

fn keys(mk: &[u32], rows: (u32, u32, u32)) -> KeysCopy {
    let mut k = KeysCopy::empty();
    k.machine_rows = rows.0;
    k.param_rows = rows.1;
    k.page_rows = rows.2;
    for key in mk {
        k.add_key(SERVICE_MACHINE, KIND_MACHINE, *key).unwrap();
    }
    k
}

fn rd(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The local kind in the head of the record at `at` (the head is the service hash, then the kind and the length as two halves).
fn kind(b: &[u8], at: usize) -> u32 {
    rd(b, at + 4) >> 16
}

/// A machine with three params on one page.
fn analog_module() -> Module {
    let mut d = Module::new();
    let m = d.machine("Analog", "ANLG");
    d.knob_page(m, "Analog", "S");
    d.knob(m, "Tone", "TONE", 64);
    let decay = d.knob(m, "Decay", "DECAY", 80);
    d.parameter(decay).max = 100 << 8;
    d.parameter(decay).flags = LATCHED;
    let play = d.knob(m, "Play", "PLAY", 0);
    d.parameter(play).max = 3 << 8;
    d.parameter(play).feel = 5;
    d
}

fn analog() -> Box<Collection> {
    declared(&analog_module())
}

/// The records `lower` writes for the collection (header words not written) and how many; the plan.
fn lowered(b: &Collection, p: &Profile, k: &KeysCopy, base: u32) -> (Vec<u8>, u32, Plan) {
    let mut plan = Plan::new();
    let mut measured = RecordSink::measure();
    lower(b, p, k, &[true; MAX_M], base, &mut measured, &mut plan).unwrap();
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    lower(b, p, k, &[true; MAX_M], base, &mut out, &mut plan).unwrap();
    assert_eq!(
        (out.at, out.count),
        (measured.at, measured.count),
        "the writing pass has the size and count the measuring pass found"
    );
    (buf, out.count, plan)
}

fn lower_err(b: &Collection, p: &Profile, k: &KeysCopy) -> Result<(), i32> {
    let mut sink = RecordSink::measure();
    lower(b, p, k, &[true; MAX_M], 0, &mut sink, &mut Plan::new())
}

/// A module that fills every pool of the largest device: 8 machines, 16 pages and 48 parameters (72 records, no count of records of its own).
fn full_pools() -> Module {
    let mut d = Module::new();
    for i in 0..MAX_M as u32 {
        d.machine("A", "A");
        d.canvas(i, "G", 0, [2, 4, 0], &[(0, BIND_LOCAL, 0)]);
    }
    for i in 0..MAX_PA as u32 {
        d.knob(i % MAX_M as u32, "P", "P", 0);
    }
    d
}

#[test]
fn a_module_that_fills_every_pool_is_checked_against_its_uses_and_one_that_understates_them_is_refused(
) {
    let b = declared(&full_pools());
    assert_eq!((b.nm, b.np, b.nparam), (MAX_M, MAX_PG, MAX_PA));
    let all: Vec<u32> = (0..MAX_M as u32).collect();
    let uses = (MAX_M as u32, MAX_PA as u32, MAX_M as u32);
    let free = Free {
        machine_rows: uses.0,
        param_rows: uses.1,
        page_rows: uses.2,
        lists: 0,
    };
    assert_eq!(check_paged(&b, &keys(&all, uses), &free), OK);
    // a module whose [uses] say fewer rows than it declares: refused, whichever pool it understates
    for under in [
        (7, uses.1, uses.2),
        (uses.0, 47, uses.2),
        (uses.0, uses.1, 7),
    ] {
        assert_eq!(
            check_paged(&b, &keys(&all, under), &free),
            E_DECL_USES,
            "{under:?}"
        );
    }
}

#[test]
fn an_entry_past_a_pool_is_refused() {
    let mut d = full_pools();
    d.machine("A", "A");
    let mut b = collection();
    assert_eq!(declare(&mut b, &d), Err(E_DECL_FULL));
    assert!(b.is_empty(), "a refused fill keeps nothing");
}

/// `check_commit` for a device with page rows.
fn check_paged(b: &Collection, k: &KeysCopy, free: &Free) -> i32 {
    check_commit(b, &DN2, k, free)
}

#[test]
fn commit_refuses_more_rows_than_uses_an_unknown_id_and_no_free_row() {
    let b = analog();
    let ok = keys(&[KEY], (1, 3, 1));
    assert_eq!(check_paged(&b, &ok, &FREE), OK);
    // more rows than [uses]
    assert_eq!(
        check_paged(&b, &keys(&[KEY], (1, 2, 1)), &FREE),
        E_DECL_USES
    );
    assert_eq!(
        check_paged(&b, &keys(&[KEY], (0, 3, 1)), &FREE),
        E_DECL_USES
    );
    // a page device needs a page row for the machine; a machine-row device none
    assert_eq!(
        check_paged(&b, &keys(&[KEY], (1, 3, 0)), &FREE),
        E_DECL_USES
    );
    assert_eq!(check_commit(&b, &DT2, &keys(&[KEY], (1, 3, 0)), &FREE), OK);
    // a machine index that is no row of the header's keys table
    assert_eq!(check_paged(&b, &keys(&[], (1, 3, 1)), &FREE), E_DECL_ID);
    // no free row
    assert_eq!(
        check_paged(
            &b,
            &ok,
            &Free {
                machine_rows: 0,
                ..FREE
            }
        ),
        E_TYPE_USED
    );
    assert_eq!(
        check_paged(
            &b,
            &ok,
            &Free {
                param_rows: 2,
                ..FREE
            }
        ),
        E_PARAM_FULL
    );
    assert_eq!(
        check_paged(
            &b,
            &ok,
            &Free {
                page_rows: 0,
                ..FREE
            }
        ),
        E_PAGE_FULL
    );
    // a list parameter with no room for it: the module is refused, not loaded with a plain knob
    let mut listed = analog();
    listed.params[0].offered = 0x21;
    let free = Free { lists: 0, ..FREE };
    assert_eq!(check_paged(&listed, &ok, &free), E_PARAM_FULL);
}

#[test]
fn a_digitakt_machine_lowers_to_the_records_the_packer_wrote() {
    let b = analog();
    let k = keys(&[KEY], (1, 3, 0));
    let (buf, count, plan) = lowered(&b, &DT2, &k, 0x1000);
    assert_eq!(
        count, 4,
        "3 params and 1 machine, no page row on a machine-row device"
    );
    assert_eq!(buf.len(), 16 + 3 * 0x54 + 0x6c);
    // PARAM 1 (Decay): the encoder row 0xcc, slot = knob position of word 1 = 2, range 0..100, default 80, raw (x 256)
    let p1 = 16 + 0x54;
    assert_eq!(
        rd(&buf, p1),
        SERVICE_MACHINE,
        "every record names its service"
    );
    assert_eq!((kind(&buf, p1), rd(&buf, p1 + 8)), (KIND_PARAM_V2, 1));
    assert_eq!((rd(&buf, p1 + 12), rd(&buf, p1 + 16)), (0xcc, 2));
    assert_eq!(
        (rd(&buf, p1 + 20), rd(&buf, p1 + 24), rd(&buf, p1 + 28)),
        (0, 100 * 256, 80 * 256)
    );
    // PARAM 2 (Play): the play row template's stock row
    assert_eq!(rd(&buf, 16 + 2 * 0x54 + 12), 0xcb);
    // MACHINE: key, clone, position 255; knobs: tune on 0, the params on 1, 2 and 4 (B C E), LEV on 7
    let m = 16 + 3 * 0x54;
    assert_eq!(
        (kind(&buf, m), rd(&buf, m + 8), rd(&buf, m + 16)),
        (2, KEY, 255),
        "kind, key, position"
    );
    assert_eq!(rd(&buf, m + 12), 0, "clone_of");
    let knobs: std::vec::Vec<u32> = (0..8).map(|j| rd(&buf, m + 8 + 20 + 4 * j)).collect();
    assert_eq!(
        knobs,
        [
            0xca,
            KNOB_PARAM,
            KNOB_PARAM | 1,
            0,
            KNOB_PARAM | 2,
            0,
            0,
            0xd1
        ]
    );
    // the voice row: the range of each knob position and the latch of word 1
    let (rng, latched) = voice_declared(&b, &DT2, &plan, 0);
    assert_eq!(
        rng,
        [
            0,
            127 * 256 << 16,
            100 * 256 << 16,
            0,
            3 * 256 << 16,
            0,
            0,
            0
        ]
    );
    assert_eq!(latched, 0b10);
}

/// A machine whose second param (word 1, default 64) is the tune role.
fn tuned() -> Box<Collection> {
    let mut d = Module::new();
    let m = d.machine("Tuned", "TUND");
    d.knob_page(m, "Tuned", "T");
    d.knob(m, "Start", "START", 0);
    let pitch = d.knob(m, "Pitch", "TUNE", 64);
    d.parameter(pitch).role = 1;
    declared(&d)
}

/// The knob words of the one machine record of a lowering of `tuned`, and the PARAM record of word 1: (template, slot, min, max, def).
fn tuned_lowered(p: &Profile) -> (Vec<u32>, (u32, u32, u32, u32, u32), ([u32; 8], u32)) {
    let b = tuned();
    let k = keys(&[KEY], (1, 2, 0));
    let (buf, _, plan) = lowered(&b, p, &k, 0x1000);
    let q = 16 + 0x54;
    let param = (
        rd(&buf, q + 12),
        rd(&buf, q + 16),
        rd(&buf, q + 20),
        rd(&buf, q + 24),
        rd(&buf, q + 28),
    );
    let m = 16 + 2 * 0x54;
    let knobs = (0..8).map(|j| rd(&buf, m + 8 + 20 + 4 * j)).collect();
    (knobs, param, voice_declared(&b, p, &plan, 0))
}

#[test]
fn a_tune_role_param_takes_the_stock_tune_knob_when_the_device_has_one() {
    let (knobs, param, (rng, _)) = tuned_lowered(&DT2);
    // the stock TUNE knob (position 0) is the param's: no knob of its own, no second TUNE
    assert_eq!(
        knobs,
        [KNOB_PARAM | 1, KNOB_PARAM, 0, 0, 0, 0, 0, 0xd1],
        "param 1 on knob 0 in place of the stock tune code; word 0 on position 1; nothing on position 2 (the voice's word 1)"
    );
    assert_eq!(
        param,
        (0xca, 0, 4 * 256, 124 * 256, 64 * 256),
        "the stock tune row template, its slot, its range"
    );
    // the voice reads word 1 at position 2: pinned to its default, the neutral pitch word; the tune word is folded into the pitch
    assert_eq!(rng[2], 64 * 256 | 64 * 256 << 16);
    assert_eq!(rng[0], 0, "the tune slot holds no voice word");
}

#[test]
fn a_tune_role_param_is_an_ordinary_knob_without_a_stock_tune_slot() {
    // a machine-row device without a stock tune row
    let mut no_tune = DT2;
    no_tune.tune_code = 0;
    let (knobs, param, (rng, _)) = tuned_lowered(&no_tune);
    assert_eq!(knobs, [0, KNOB_PARAM, KNOB_PARAM | 1, 0, 0, 0, 0, 0xd1]);
    assert_eq!(param, (0xcc, 2, 0, 127 * 256, 64 * 256));
    assert_eq!(rng[2], 127 * 256 << 16);
    // a page device has no tune slot either
    let (knobs, param, _) = tuned_lowered(&DN2);
    assert_eq!(knobs[1], 0, "page devices keep knobs in page records");
    assert_eq!(param, (0xd5, 25 + 2, 0, 127 * 256, 64 * 256));
}

/// The peer-CPU voice host clamps by word: a tune-role word is pinned to its default (so the voice reads the neutral pitch word, however the stock sound object holds the knob it does
/// not have), every other word is its declared range and a word past the machine's parameters is as wide as the host takes.
#[test]
fn the_voice_word_ranges_pin_a_tune_role_word_to_its_default() {
    let b = tuned();
    let k = keys(&[KEY], (1, 2, 0));
    let (_, _, plan) = lowered(&b, &DT2, &k, 0x1000);
    let r = voice_word_ranges(&b, &DT2, &plan, 0);
    assert_eq!(r[0], (0, 127 * 256), "START: declared");
    assert_eq!(r[1], (64 * 256, 64 * 256), "PITCH on the tune slot: pinned");
    assert_eq!(r[2], (0, 0xffff), "no parameter");
    let mut no_tune = DT2;
    no_tune.tune_code = 0;
    let (_, _, plan) = lowered(&b, &no_tune, &k, 0x1000);
    assert_eq!(
        voice_word_ranges(&b, &no_tune, &plan, 0)[1],
        (0, 127 * 256),
        "an ordinary knob keeps its range"
    );
}

/// The commit hands `apply` the display step of a tune-role parameter: 8 eighths of a semitone for each unit on the stock TUNE slot, 3 on the module's own knob; 0 for any other parameter.
#[test]
fn the_apply_args_give_a_tune_role_param_its_display_step() {
    let b = tuned();
    let k = keys(&[KEY], (1, 2, 0));
    let (_, _, plan) = lowered(&b, &DT2, &k, 0x1000);
    let args = apply_args(&b, &DT2, &plan);
    assert_eq!((args.tune[0], args.tune[1]), (0, 8));
    let mut no_tune = DT2;
    no_tune.tune_code = 0;
    let (_, _, plan) = lowered(&b, &no_tune, &k, 0x1000);
    assert_eq!(apply_args(&b, &no_tune, &plan).tune[1], 3);
}

/// A sample-slot parameter stores in the stock encoder row and its feel role is the slot (`DK_ROW_SLOT`); a tune-role parameter on the stock TUNE slot follows the tune role; any other
/// parameter follows its own row.
#[test]
fn the_apply_args_name_the_feel_role_of_each_param() {
    let mut d = Module::new();
    let m = d.machine("Slots", "SLOT");
    d.knob_page(m, "Slots", "S");
    let slot = d.knob(m, "Sample", "SMP", 0);
    d.parameter(slot).max = 15 << 8;
    d.parameter(slot).feel = 6;
    d.knob(m, "Start", "START", 0);
    let pitch = d.knob(m, "Pitch", "TUNE", 64);
    d.parameter(pitch).role = 1;
    let b = declared(&d);
    let k = keys(&[KEY], (1, 3, 0));
    let p = DT2;
    let (buf, _, _) = lowered(&b, &p, &k, 0x1000);
    // the slot's PARAM record copies the encoder row (the first record: template at +12)
    assert_eq!(rd(&buf, 16 + 12), p.tpl[0]);
    // each PARAM record carries the role after its texts (record head 8 + body offset 72)
    let role = |k: usize| rd(&buf, 16 + k * LEN_PARAM_V2 as usize + 8 + 72);
    assert_eq!([role(0), role(1), role(2)], [6, 0, 4]);
}

fn shot() -> Box<Collection> {
    let mut d = Module::new();
    let m = d.machine("Shot", "SHOT");
    d.knob_page(m, "SHOT", "S");
    let smp = d.knob(m, "Sample", "SMP", 0);
    let start = d.knob(m, "Start", "START", 0);
    d.parameter(smp).on_click = 0x1100;
    d.parameter(smp).arg = 0x77;
    d.canvas(
        m,
        "SHOT",
        1,
        [0x1200, 0x1300, 0x88],
        &[(0, BIND_PARAM, start)],
    );
    d.canvas(
        m,
        "SHOT WAVE",
        2,
        [0x1400, 0x1500, 0x99],
        &[(4, BIND_PARAM, start), (6, BIND_LOCAL, 0)],
    );
    declared(&d)
}

#[test]
fn a_digitone_machine_with_canvas_pages_lowers_pages_and_native_records() {
    let b = shot();
    let (buf, count, plan) = lowered(&b, &DN2, &keys(&[KEY], (1, 2, 1)), 0x1000);
    // 2 params, 1 machine, 1 page, 1 action, 2 native pages (v2)
    assert_eq!(count, 7);
    assert_eq!(buf.len(), 16 + 2 * 0x54 + 0x6c + 0x60 + 0x10 + 2 * 0x98);
    // slot = 25 + knob position: word 0 at position 1, word 1 at position 2
    assert_eq!(rd(&buf, 16 + 8 + 8), 25 + 1);
    assert_eq!(
        rd(&buf, 16 + 12),
        0xd5,
        "the Digitone II template of the default row"
    );
    assert_eq!(rd(&buf, 16 + 0x54 + 8 + 8), 25 + 2);
    let page = 16 + 2 * 0x54 + 0x6c;
    assert_eq!(kind(&buf, page), 3);
    let act = page + 0x60;
    assert_eq!(
        (kind(&buf, act), rd(&buf, act + 8), rd(&buf, act + 12)),
        (KIND_ACTION, 0, 0x100),
        "action: param 0, image offset"
    );
    let n0 = act + 0x10;
    assert_eq!(
        (
            kind(&buf, n0),
            rd(&buf, n0 + 8),
            rd(&buf, n0 + 16),
            rd(&buf, n0 + 20)
        ),
        (KIND_NATIVE_PAGE_V2, 2, 0x200, 0x300)
    );
    assert_eq!(
        (rd(&buf, n0 + 8 + 40), rd(&buf, n0 + 8 + 44)),
        (0, 1),
        "page 0, overlay flag"
    );
    let b0 = n0 + 8 + 48;
    assert_eq!(
        (rd(&buf, b0), rd(&buf, b0 + 4), rd(&buf, b0 + 8)),
        (1, 1, 0),
        "param file index 1 on encoder 0"
    );
    let n1 = n0 + 0x98;
    assert_eq!(
        (rd(&buf, n1 + 8 + 40), rd(&buf, n1 + 8 + 44)),
        (1, 2),
        "page 1, wide flag"
    );
    let b1 = n1 + 8 + 48;
    assert_eq!(
        (rd(&buf, b1 + 12), rd(&buf, b1 + 16), rd(&buf, b1 + 20)),
        (2, 0, 6),
        "local 0 on encoder 6"
    );
    let args = apply_args(&b, &DN2, &plan);
    assert_eq!(
        (args.click[0], args.native[0], args.native[1]),
        (0x77, 0x88, 0x99)
    );
}

/// `analog` with a canvas page of `flags` that binds its control `local` to `slot`.
fn with_canvas(flags: u32, local: u32, slot: usize) -> Box<Collection> {
    let mut d = analog_module();
    d.canvas(
        0,
        "W",
        flags,
        [0x1400, 0x1500, 0],
        &[(slot, BIND_LOCAL, local)],
    );
    declared(&d)
}

#[test]
fn one_canvas_page_without_flags_is_a_v1_page() {
    let b = with_canvas(0, 3, 5);
    let (buf, _, _) = lowered(&b, &DN2, &keys(&[KEY], (1, 3, 1)), 0);
    let n = buf.len() - 0x90;
    assert_eq!(
        (kind(&buf, n), rd(&buf, n + 8)),
        (KIND_NATIVE_PAGE, 1),
        "native page, version 1"
    );
    assert_eq!(
        (
            rd(&buf, n + 8 + 40),
            rd(&buf, n + 8 + 44),
            rd(&buf, n + 8 + 48)
        ),
        (2, 3, 5)
    );
}

#[test]
fn a_flagged_canvas_page_alone_is_an_incomplete_v2_pair_that_the_registry_refuses() {
    let b = with_canvas(2, 0, 0);
    let (buf, _, _) = lowered(&b, &DN2, &keys(&[KEY], (1, 3, 1)), 0);
    let n = buf.len() - 0x98;
    assert_eq!(kind(&buf, n), KIND_NATIVE_PAGE_V2);
    let mut set = dkrt_svc_machines::native_page::PageSet::<8>::new();
    assert!(set.claim(KIND_NATIVE_PAGE_V2, KEY, rd(&buf, n + 8 + 40)));
    assert!(!set.complete());
}

#[test]
fn the_playhead_flag_rides_with_the_wide_flag_and_the_record_check_takes_it() {
    let b = with_canvas(2 | 4, 0, 0);
    let (buf, _, _) = lowered(&b, &DN2, &keys(&[KEY], (1, 3, 1)), 0);
    let n = buf.len() - 0x98;
    assert_eq!(kind(&buf, n), KIND_NATIVE_PAGE_V2);
    assert_eq!(
        (rd(&buf, n + 8 + 40), rd(&buf, n + 8 + 44)),
        (1, 6),
        "page 1, wide and playhead flags"
    );
}

#[test]
fn a_param_beyond_the_devices_knob_positions_or_outside_its_glyph_range_is_refused() {
    let mut d = Module::new();
    let m = d.machine("A", "A");
    for _ in 0..7 {
        d.knob(m, "P", "P", 0);
    }
    let b = declared(&d);
    let k = keys(&[KEY], (1, 7, 1));
    // the Digitakt has six knob positions for words, the Digitone eight
    assert_eq!(lower_err(&b, &offering(&[]), &k), Err(E_PARAM_FULL));
    assert!(lower_err(&b, &DN2, &k).is_ok());
    let b = &mut *analog();
    b.params[0].row = 3; // on/off wants 0 to 1, the param has 0 to 127
    assert_eq!(lower_err(b, &DN2, &keys(&[KEY], (1, 3, 1))), Err(E_FORMAT));
}

/// One machine with `n` knobs.
fn knobs(n: usize) -> Box<Collection> {
    let mut d = Module::new();
    let m = d.machine("A", "A");
    for _ in 0..n {
        d.knob(m, "P", "P", 0);
    }
    declared(&d)
}

/// The Digitakt with the words of the sound it offers or without.
fn offering(words: &'static [u8]) -> Profile {
    Profile { words, ..DT2 }
}

#[test]
fn a_machine_that_fits_the_knobs_lowers_to_the_same_bytes_where_there_are_words_too() {
    for n in 1..=DT2.nslots as usize {
        let (b, k) = (knobs(n), keys(&[KEY], (1, n as u32, 1)));
        let (with, _, _) = lowered(&b, &offering(&[29, 30]), &k, 0);
        let (without, _, _) = lowered(&b, &offering(&[]), &k, 0);
        assert_eq!(with, without, "{n} knobs");
    }
}

#[test]
fn a_larger_machine_with_its_own_voice_puts_its_last_parameters_on_the_words() {
    let (b, k) = (&mut *knobs(7), keys(&[KEY], (1, 7, 1)));
    (b.params[5].keeps_level, b.params[6].keeps_level) = (true, true);
    let (buf, _, _) = lowered(b, &offering(&[29, 30]), &k, 0);
    let slot = |i: usize| rd(&buf, 16 + i * LEN_PARAM_V2 as usize + 8 + 8);
    let word = |word| NativeSlot { unit: 0, word }.encode();
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6].map(slot),
        [1, 2, 4, 5, 6, word(29), word(30)]
    );
    // the machine's knobs: the level keeps its own knob
    let machine = 16 + 7 * LEN_PARAM_V2 as usize + 8 + 20;
    let knob = |j: usize| rd(&buf, machine + 4 * j);
    assert_eq!(knob(7), DT2.level_code);
    assert_eq!(knob(3), 0);
    // a machine with no voice of its own plays the stock sample, whose number stays in the words
    let mut sink = RecordSink::measure();
    let silent = lower(b, &DT2, &k, &[false; MAX_M], 0, &mut sink, &mut Plan::new());
    assert_eq!(silent, Err(E_PARAM_FULL));
}

#[test]
fn a_digitone_knob_page_has_the_short_name_and_title_it_was_given() {
    let b = sine();
    let (buf, _, _) = lowered(&b, &DN2, &keys(&[KEY], (1, 1, 1)), 0);
    let page = 16 + 0x54 + 0x6c;
    assert_eq!(kind(&buf, page), 3);
    assert_eq!(&buf[page + 8 + 4 * 10..][..5], b"SNE\0\0");
    assert_eq!(&buf[page + 8 + 4 * 10 + 24..][..5], b"Sine\0");
}

fn sine() -> Box<Collection> {
    let mut d = Module::new();
    let m = d.machine("Sine", "SIN");
    d.knob_page(m, "Sine", "SNE");
    d.knob(m, "Level", "LEVEL", 127);
    declared(&d)
}

// ---- the commit over a FakeCore ------------------------------------------------------------------------------------------------------

/// The words of `rows_info` the commit reads: the profile of `p` (version 3) and the rows the registry has (8 machines, 16 parameters, 8 pages).
fn rows_info(p: &Profile) -> Vec<u32> {
    let mut t = std::vec![0u32; w::WORDS];
    t[w::VERSION] = 3;
    t[w::DEVICE] = p.device;
    // the page rows of the device that has them: the table `page_rows` is placed over these
    if p.pages {
        t[w::PG_ROWS] = 0x60_0000;
        t[w::PG_ROW_SIZE] = 0x54;
    }
    t[w::SLOT_BASE] = p.slot_base;
    t[w::P_CLONE] = p.clone_of;
    t[w::P_LEVEL] = p.level;
    t[w::P_OWN] = p.own_dsp as u32;
    t[w::P_TUNE] = p.tune_code;
    t[w::P_TUNE_SLOT] = p.tune_slot;
    t[w::P_LEVEL_CODE] = p.level_code;
    t[w::P_LEVEL_KNOB] = p.level_knob;
    t[w::P_NSLOTS] = p.nslots;
    t[w::P_SLOTS..w::P_SLOTS + 8].copy_from_slice(&p.slots);
    t[w::P_TPL..w::P_TPL + 6].copy_from_slice(&p.tpl);
    // the machine rows of core/rows (64 bytes), from type 0
    t[w::M_ROWS] = 0x30_0000;
    t[w::M_ROW_SIZE] = 64;
    t[w::O_F0] = 8;
    t[w::O_CLONE] = 44;
    t[w::O_POS] = 48;
    t[w::O_OWN] = 52;
    t[w::O_NAME] = 56;
    t[w::O_SNAME] = 60;
    t[w::LIST_STOCK] = 0x4700_0000;
    t[w::M_DYN_N] = 8;
    t[w::P_DYN_N] = 16;
    t[w::PG_DYN_N] = 8;
    t
}

/// The owner started over `core` with the registry of `p`, as the lifecycle starts it (`Provider::start_in`): it opens the tables of the parameter, machine-type and page rows.
fn started(core: &mut FakeCore, p: &Profile) -> OwnerBox<Machines> {
    core.device = p.device;
    core.set_rows_info(rows_info(p));
    core.place_param_blocks(dkrt_svc_rows::image_tables);
    start_boxed::<Machines>(core).expect("the owner starts")
}

/// The commit of module record `rec`, which declares `module`.
fn commit_of(
    owner: &mut Machines,
    core: &FakeCore,
    rec: usize,
    module: &Module,
    phase: u32,
    k: &KeysCopy,
    sink: &mut RecordSink,
) -> i32 {
    core.declared
        .borrow_mut()
        .insert(rec as u8 + 1, module.0.clone());
    let mut ctx = ModuleCommitCtx::new(phase, 0x1000, 0x4000, k, sink);
    ctx.declared = module.0.counts();
    Records::commit(owner, core, rec, &ctx).err().unwrap_or(OK)
}

fn commit(
    owner: &mut Machines,
    core: &FakeCore,
    module: &Module,
    phase: u32,
    k: &KeysCopy,
    sink: &mut RecordSink,
) -> i32 {
    commit_of(owner, core, 0, module, phase, k, sink)
}

/// A machine with a knob and a second one that has a click action.
fn clicking() -> Module {
    let mut d = Module::new();
    let m = d.machine("Analog", "ANLG");
    d.knob_page(m, "Analog", "S");
    d.knob(m, "Tone", "TONE", 64);
    let go = d.knob(m, "Go", "GO", 0);
    d.parameter(go).on_click = 0x2000;
    d.parameter(go).arg = 5;
    d
}

#[test]
fn the_commit_measures_then_writes_the_same_records_declares_the_rows_and_closes_the_collection() {
    let _lock = locked();
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DT2);
    begin_pools(&mut owner, 0);
    let module = clicking();
    let k = keys(&[KEY], (1, 2, 0));
    let mut measured = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut measured
        ),
        OK
    );
    // 2 params, 1 machine, 1 action
    assert_eq!(
        (measured.count, measured.at),
        (4, 16 + 2 * 0x54 + 0x6c + 0x10)
    );
    assert_eq!(
        measured.rows, [0; 3],
        "the rows are counted when they are written"
    );
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::WRITE,
            &k,
            &mut out
        ),
        OK
    );
    assert_eq!((out.count, out.at, out.rows), (4, measured.at, [1, 2, 0]));
    let act = 16 + 2 * 0x54 + 0x6c;
    assert_eq!(
        (kind(&buf, act), rd(&buf, act + 8), rd(&buf, act + 12)),
        (KIND_ACTION, 1, 0x2000 - 0x1000),
        "the action of the second param, as an image offset"
    );
    // the callback argument waits for `apply`
    assert_eq!(owner.open_collection().args().map(|a| a.click[0]), Some(5));
    // the declare pass (after the walker's check) closes the collection
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::DECLARE,
            &k,
            &mut out
        ),
        OK
    );
    assert!(owner.open_collection().collection().machines.is_empty());
}

#[test]
fn a_parameters_glyph_waits_in_the_apply_arguments_in_file_order_and_adds_no_record() {
    let _lock = locked();
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DT2);
    begin_pools(&mut owner, 0);
    let mut module = clicking();
    module.parameter(1).on_click = 0;
    module.parameter(1).glyph = 0x7000;
    let k = keys(&[KEY], (1, 2, 0));
    let mut measured = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut measured
        ),
        OK
    );
    // 2 params and 1 machine: the glyph is no record
    assert_eq!((measured.count, measured.at), (3, 16 + 2 * 0x54 + 0x6c));
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::WRITE,
            &k,
            &mut out
        ),
        OK
    );
    let glyphs = owner
        .open_collection()
        .args()
        .map(|a| (a.glyph[0], a.glyph[1]));
    assert_eq!(
        glyphs,
        Some((0, 0x7000)),
        "the second parameter has the glyph"
    );
}

#[test]
fn the_commit_refuses_without_a_registry_a_bad_entry_and_a_provider_with_machines() {
    let _lock = locked();
    let mut owner = Box::new(owner::owner());
    let k = keys(&[KEY], (1, 2, 0));
    let module = clicking();
    // no rows_info in the image
    let core = FakeCore::new();
    core.place(&mut *owner);
    begin_pools(&mut owner, 0);
    let mut sink = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        E_NO_REGISTRY
    );
    owner.open_collection().end();
    // an entry the collection refuses is the commit's result, before anything is checked
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DT2);
    begin_pools(&mut owner, 0);
    let mut bad = clicking();
    bad.parameter(0).max = 128 << 8;
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &bad,
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        E_FORMAT
    );
    owner.open_collection().end();
    // a module that declared no machine commits nothing and needs no registry
    let core = FakeCore::new();
    begin_pools(&mut owner, 0);
    let mut sink = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &Module::new(),
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        OK
    );
    assert_eq!((sink.count, sink.at), (0, RecordSink::HEADER));
    // a provider adds no machine row of its own
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DT2);
    begin_pools(&mut owner, dkrt_abi::PROVIDER_BASE);
    assert_eq!(
        commit_of(
            &mut owner,
            &core,
            dkrt_abi::PROVIDER_BASE,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut RecordSink::measure()
        ),
        E_FORMAT
    );
    owner.open_collection().end();
}

// ---- golden lowered records -----------------------------------------------------------------------------------------------------

// `tests/fixtures/records/lowered.golden` holds the records the builder calls of these cases lowered to before the collect moved into the services, grouped by the service that
// owns each kind (machines: PARAM, MACHINE, PAGE, ACTION, native pages; fx: EFFECT). This test writes the machines' lines of every case and compares them with the file's.
// A change of the lowering changes the file on purpose: `DKRT_UPDATE_GOLDEN=1 cargo test golden` rewrites the machines' and the effects' lines of it (the fx crate has the same
// test for its own), and the diff is the review.

fn hex(b: &[u8]) -> std::string::String {
    b.iter().map(|x| std::format!("{x:02x}")).collect()
}

/// The lines of one case: its records, what the commit takes from the collection for the voice rows and the callback arguments.
fn golden_case(
    name: &str,
    b: &Collection,
    p: &Profile,
    k: &KeysCopy,
    base: u32,
) -> std::string::String {
    use std::fmt::Write;
    let mut s = std::string::String::new();
    writeln!(s, "case {name}").unwrap();
    let (buf, count, plan) = if b.is_empty() {
        (std::vec![0u8; 16], 0, Plan::new())
    } else {
        lowered(b, p, k, base)
    };
    let mut at = 16;
    let mut recs = 0;
    while at < buf.len() {
        let kind_len = rd(&buf, at + 4);
        let (kind, len) = (kind_len >> 16, (kind_len & 0xffff) as usize);
        writeln!(s, "record {kind} {}", hex(&buf[at..at + len])).unwrap();
        at += len;
        recs += 1;
    }
    assert_eq!(recs, count);
    for m in 0..b.nm {
        let (rng, latched) = voice_declared(b, p, &plan, m);
        writeln!(
            s,
            "voice {m} {} {latched:08x}",
            rng.iter()
                .map(|w| std::format!("{w:08x}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
        .unwrap();
    }
    let args = apply_args(b, p, &plan);
    let clicks = (0..b.nparam)
        .filter(|&i| b.params[i].click != 0 && plan.file[i] != u8::MAX)
        .count();
    let natives = (0..b.np).filter(|&i| b.pages[i].canvas).count();
    let join = |v: &[u32]| {
        v.iter()
            .map(|w| std::format!("{w:08x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    writeln!(
        s,
        "args click {} native {}",
        join(&args.click[..clicks]),
        join(&args.native[..natives])
    )
    .unwrap();
    s
}

fn golden_text() -> std::string::String {
    let mut s = std::string::String::new();
    let empty = collection();
    let one = keys(&[KEY], (1, 3, 1));
    s += &golden_case(
        "dt2-analog",
        &analog(),
        &DT2,
        &keys(&[KEY], (1, 3, 0)),
        0x1000,
    );
    s += &golden_case("dn2-analog", &analog(), &DN2, &one, 0x1000);
    s += &golden_case(
        "dn2-shot-canvas-pages",
        &shot(),
        &DN2,
        &keys(&[KEY], (1, 2, 1)),
        0x1000,
    );
    s += &golden_case("dn2-v1-canvas-page", &with_canvas(0, 3, 5), &DN2, &one, 0);
    s += &golden_case(
        "dn2-sine-knob-page",
        &sine(),
        &DN2,
        &keys(&[KEY], (1, 1, 1)),
        0,
    );
    s += &golden_case("dt2-effect", &empty, &DT2, &keys(&[], (0, 0, 0)), 0);
    s += &golden_case("dt2-effect-mix-64", &empty, &DT2, &keys(&[], (0, 0, 0)), 0);
    s += &golden_case(
        "dt2-commit-demo",
        &commit_demo(),
        &DT2,
        &keys(&[KEY], (1, 3, 0)),
        0x1000,
    );
    s += &golden_case(
        "dn2-commit-demo",
        &commit_demo(),
        &DN2,
        &keys(&[KEY], (1, 3, 1)),
        0x1000,
    );
    s
}

/// `tests/fixtures/modules/commit-demo`: the machine with three parameters (one latched, one with a click action).
fn commit_demo() -> Box<Collection> {
    let mut d = Module::new();
    let m = d.machine("Commit", "CMT");
    d.knob_page(m, "Commit", "CMT");
    d.knob(m, "Tone", "TONE", 64);
    let mode = d.knob(m, "Mode", "MODE", 0);
    d.parameter(mode).max = 3 << 8;
    d.parameter(mode).flags = LATCHED;
    let go = d.knob(m, "Go", "GO", 0);
    d.parameter(go).on_click = 0x2000;
    declared(&d)
}

/// The lines of the golden file that belong to this service: the case headers, the machines' records, the voice and the args lines.
fn mine(line: &str) -> bool {
    line.starts_with("case ")
        || line.starts_with("voice ")
        || line.starts_with("args ")
        || (line.starts_with("record ")
            && line
                .split(' ')
                .nth(2)
                .is_some_and(|h| h.starts_with(&std::format!("{SERVICE_MACHINE:08x}"))))
}

#[test]
fn the_lowered_records_of_the_golden_cases_are_the_recorded_bytes() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/records/lowered.golden");
    let text = golden_text();
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let want: Vec<&str> = want.lines().filter(|l| mine(l)).collect();
    let have: Vec<&str> = text.lines().collect();
    if let Some(at) = (0..want.len().max(have.len())).find(|i| want.get(*i) != have.get(*i)) {
        panic!(
            "the lowered records differ from {} at the machines' line {}:\n  now:      {}\n  recorded: {}",
            path.display(),
            at + 1,
            have.get(at).unwrap_or(&"(end)"),
            want.get(at).unwrap_or(&"(end)")
        );
    }
}

#[test]
fn nothing_of_the_rows_is_declared_before_the_declare_pass_and_a_refused_block_leaves_them_as_they_were(
) {
    let _lock = locked();
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DN2);
    // a pinned number is a run-time type of the device's profile
    core.device = dkrt_abi::profiles::DN2.id;
    // the module DSP part claimed a voice row for the pinned machine type 0x12, which has a note_on routine
    const PINNED: u32 = 0x12;
    owner::seed(owner.voices_mut().rows_mut(), |d| {
        d.row_owner[0] = 1;
        d.row_type[0] = PINNED;
        d.row_note_on[0] = 1;
    });
    begin_pools(&mut owner, 0);
    let mut module = Module::new();
    let m = module.machine("Analog", "ANLG");
    let q = module.knob(m, "Decay", "DECAY", 80);
    module.parameter(q).max = 100 << 8;
    module.parameter(q).flags = LATCHED;
    let k = keys(&[PINNED], (1, 1, 1));
    let mut measured = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut measured
        ),
        OK
    );
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::WRITE,
            &k,
            &mut out
        ),
        OK
    );
    // the loader's walker refuses the block here: it never gives the declare pass, and the rows are as they were
    assert_eq!(
        (
            owner.voices().rows().image().row_rng[0],
            owner.voices().rows().image().row_latched[0],
        ),
        ([0; 8], 0)
    );
    Provider::detach(&mut *owner, &core, ConsumerId::new(1));
    assert_eq!(
        (
            owner.voices().rows().image().row_rng[0],
            owner.voices().rows().image().row_latched[0],
        ),
        ([0; 8], 0)
    );
    // a block that passes: the declare pass puts the ranges and the latch in the row
    begin_pools(&mut owner, 0);
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::WRITE,
            &k,
            &mut out
        ),
        OK
    );
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::DECLARE,
            &k,
            &mut out
        ),
        OK
    );
    assert_eq!(owner.voices().rows().image().row_latched[0], 1);
    assert_eq!(owner.voices().rows().image().row_rng[0][1], 100 * 256 << 16);
}

/// The loader's step before `init`: the scratch sized from the keys and lent to `begin`; the bytes lent.
fn begin_over_keys(owner: &mut Machines, core: &FakeCore, k: &KeysCopy) -> usize {
    let bytes = Records::scratch_bytes(owner, core, k);
    Records::begin(owner, core, 0, k, load_scratch(bytes));
    bytes
}

#[test]
fn the_scratch_is_the_bytes_of_the_collection_the_header_counts_allow() {
    let core = FakeCore::new();
    let owner = owner::owner();
    let ask = |k: &KeysCopy| Records::scratch_bytes(&owner, &core, k);
    assert_eq!(
        ask(&keys(&[], (0, 0, 0))),
        0,
        "a module with no machine needs no collection"
    );
    // machines and parameters are the header's counts; the pages are the device's pool, as a page count is no header count
    assert_eq!(
        ask(&keys(&[KEY], (1, 3, 1))),
        size_of::<CMachine>() + MAX_PG * size_of::<CPage>() + 3 * size_of::<CParam>()
    );
    // a header that counts more than any device has rows for is given the pools, no more
    assert_eq!(
        ask(&keys(&[KEY], (1000, 1000, 1))),
        CollectionSize::pools().bytes()
    );
    // the size the service counts for `Records::scratch_bytes` is the size `begin` lays
    assert_eq!(
        CollectionSize::of(&keys(&[KEY], (1, 3, 1))).bytes(),
        ask(&keys(&[KEY], (1, 3, 1)))
    );
}

#[test]
fn a_module_that_declares_more_than_its_header_counts_is_refused_at_the_commit_and_writes_nothing_past_the_block(
) {
    let mut owner = Box::new(owner::owner());
    let core = FakeCore::new();
    core.place(&mut *owner);
    let k = keys(&[KEY], (1, 1, 1));
    let bytes = begin_over_keys(&mut owner, &core, &k);
    assert_ne!(bytes, 0);
    // the second parameter and the second machine are past the block
    let mut module = Module::new();
    for name in ["A", "B"] {
        let m = module.machine(name, name);
        module.knob(m, "P", "P", 0);
        module.knob(m, "Q", "Q", 0);
    }
    let mut sink = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        E_DECL_USES
    );
    assert!(
        owner.open_collection().collection().is_empty(),
        "a refused fill keeps nothing"
    );
}

#[test]
fn a_block_shorter_than_the_collection_was_sized_for_refuses_the_entries_it_has_no_room_for() {
    let mut owner = Box::new(owner::owner());
    let core = FakeCore::new();
    core.place(&mut *owner);
    let size = CollectionSize::pools();
    // SAFETY: the block is leaked; it holds two machines, less than the machines array was sized for: an array that does not fit whole has no room at all
    unsafe {
        owner
            .open_collection()
            .begin(0, &size, load_scratch(2 * size_of::<CMachine>()))
    };
    let k = keys(&[KEY], (1, 1, 0));
    let mut sink = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &clicking(),
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        E_DECL_USES
    );
    assert_eq!(owner.open_collection().collection().nm, 0);
}

#[test]
fn the_collection_is_dropped_when_it_ends_and_its_arrays_are_not_read_again() {
    let mut owner = Box::new(owner::owner());
    begin_pools(&mut owner, 0);
    assert!(!owner.open_collection().collection().machines.is_empty());
    owner.open_collection().end();
    assert!(owner.open_collection().collection().machines.is_empty());
}

/// A bound between two parameters of one machine is declared once on both and reaches `apply` in file order.
#[test]
fn a_bound_between_two_parameters_reaches_apply() {
    let mut d = Module::new();
    let m = d.machine("A", "A");
    let start = d.knob(m, "S", "S", 0);
    let end = d.knob(m, "E", "E", 127);
    d.knob(m, "O", "O", 0);
    d.parameter(end).above = start;
    d.parameter(end).min_gap = 16;
    let b = declared(&d);
    let k = keys(&[KEY], (1, 2, 0));
    let (_, _, plan) = lowered(&b, &DT2, &k, 0x1000);
    let args = apply_args(&b, &DT2, &plan);
    assert_eq!(
        (args.bound[0], args.bound[1], args.bound[2]),
        ((2, 16), (0, 0), (0, 0))
    );
}

// ---- the passes of a commit ---------------------------------------------------------------------------------------------------

#[test]
fn a_module_with_tables_commits_its_rows_once() {
    let _lock = locked();
    let mut core = FakeCore::new();
    let mut owner = started(&mut core, &DT2);
    let k = keys(&[KEY], (1, 2, 0));
    begin_pools(&mut owner, 0);
    let mut measured = RecordSink::measure();
    let module = clicking();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut measured
        ),
        OK
    );
    // a second pass fills nothing again
    let mut again = RecordSink::measure();
    assert_eq!(
        commit(
            &mut owner,
            &core,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut again
        ),
        OK
    );
    assert_eq!((again.at, again.count), (measured.at, measured.count));
}

/// The places the voice row names, against the table that the DSP adapter's test reads too (voice_places_cases.txt): a machine of the most parameters included.
#[test]
fn the_voice_row_names_the_place_of_every_word() {
    for line in include_str!("voice_places_cases.txt").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let head: Vec<&str> = line.split('|').next().unwrap().split_whitespace().collect();
        let p = if head[0] == "dt2" { &DT2 } else { &DN2 };
        let (plain, keeps): (usize, usize) = (head[1].parse().unwrap(), head[2].parse().unwrap());
        let n = plain + keeps;
        let (b, k) = (&mut *knobs(n), keys(&[KEY], (1, n as u32, 1)));
        for q in &mut b.params[plain..n] {
            q.keeps_level = true;
        }
        let (_, _, plan) = lowered(b, p, &k, 0);
        let want = u32::from_str_radix(head[3], 16).unwrap();
        assert_eq!(voice_places(b, p, &plan, 0), want, "{line}");
    }
}
