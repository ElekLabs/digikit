//! The per-type tables of a run-time machine type on a peer-CPU device's tables: names of 8 bytes, a permission long whose second halfword is the digital-track mask, a
//! page map of 132 bytes per type and the three boot-built reverse maps of 10 longs per type.
use super::*;
use dkrt_abi::mem::FwMem;
use dkrt_svc_rows::RowTable;
use dkrt_test_support::FakeCore;

const NAMES: u32 = 0x10_0000;
const PERMIT: u32 = 0x11_0000;
const PERTYPE: u32 = 0x12_0000;
const M_ROWS: u32 = 0x30_0000;
const PAGEMAP: u32 = 0x13_0000;
const RAM: [u32; 3] = [0x14_0000, 0x15_0000, 0x16_0000];
const P_TABLE: u32 = 0x20_0000;
const ROW: u32 = 52;
const FIRST_DYN: u32 = 64;
const DYN_ROWS: u32 = 505;
/// The digital-track permission of the stock digital types (finding 175: classes 4 to 11).
const DIGITAL: u32 = 0xff0;
const NONE: u32 = 0x13;
const CLONE: u32 = 0;
const TUNE: u32 = 0x9e;
const LONG: u32 = 0x5000;
const SHORT: u32 = 0x5100;

fn core() -> FakeCore {
    let mut t = std::vec![0u32; w::WORDS];
    t[w::M_ROWS] = M_ROWS;
    t[w::M_ROW_SIZE] = 64;
    t[w::O_LONG] = 0;
    t[w::O_SHORT] = 4;
    t[w::O_F0] = 8;
    t[w::O_CLONE] = 44;
    t[w::O_POS] = 48;
    t[w::O_OWN] = 52;
    t[w::O_NAME] = 56;
    t[w::O_SNAME] = 60;
    t[w::KNOBS] = 8;
    t[w::M_DYN0] = FIRST_DYN;
    t[w::M_DYN_N] = 8;
    t[w::NAMES] = NAMES;
    t[w::NAME_STRIDE] = 8;
    t[w::PERMIT] = PERMIT;
    t[w::PERMIT_STRIDE] = 4;
    t[w::PERTYPE] = PERTYPE;
    t[w::PAGEMAP] = PAGEMAP;
    t[w::PAGEMAP_STRIDE] = 132;
    t[w::RAM_A..w::RAM_A + 3].copy_from_slice(&RAM);
    t[w::RAM_LONGS] = 10;
    t[w::RAM_KEY_A] = 0x11;
    t[w::RAM_KEY_B] = 0x10;
    t[w::RAM_KEY_C] = 0x80;
    t[w::P_TABLE] = P_TABLE;
    t[w::PF_SIZE] = ROW;
    t[w::P_DYN0] = DYN_ROWS;
    t[w::P_DYN_N] = 64;
    let mut c = FakeCore::new();
    c.set_rows_info(t);
    c.place_param_blocks(dkrt_svc_rows::image_tables);
    let mut m = c.mem.borrow_mut();
    // the stock digital machine (type 0) and a stock analog one (type 8); the gap row below the run-time range empties everything
    m.insert(PERMIT, DIGITAL);
    m.insert(PERMIT + 4 * 8, 0x007);
    m.insert(NAMES + 8 * CLONE, 0x4000_0000);
    m.insert(PERTYPE, 0x0505_0505);
    // page map: the clone's row names three of the clone's own parameters among the common ones; the gap row is empty
    let clone_row = [NONE, TUNE, 0xa5, 0xa4, 0x40, 0x41, 0x42];
    for (i, v) in clone_row.iter().enumerate() {
        m.insert(PAGEMAP + 132 * CLONE + 4 * i as u32, *v);
    }
    for i in 0..33 {
        m.insert(PAGEMAP + 132 * (FIRST_DYN - 1) + 4 * i, NONE);
        if i as usize >= clone_row.len() {
            m.insert(PAGEMAP + 132 * CLONE + 4 * i, NONE);
        }
    }
    // parameter rows by code: owner, slot, key halfword (word 6, high) and key (word 7)
    let mut row = |code: u32, owner: u32, slot: u32, kind: u32, key: u32| {
        let at = P_TABLE + code * ROW;
        m.insert(at, owner);
        m.insert(at + 4, slot);
        m.insert(at + 0x18, kind << 16 | 0xffff);
        m.insert(at + 0x1c, key);
    };
    row(TUNE, CLONE, 0x12, 0x11, 0x81);
    row(0xa5, CLONE, 0x19, 0x14, 0x84);
    row(0xa4, CLONE, 0x1a, 0x18, 0x88);
    for (n, code) in [0x40, 0x41, 0x42].into_iter().enumerate() {
        row(
            code,
            0x2f,
            0x20 + n as u32,
            0x46 + n as u32,
            0x90 + n as u32,
        );
    }
    // the machine's own parameters in the run-time block: the template's owner, the framed slot of knob positions 6 and 7 and keys of their own
    row(DYN_ROWS, 6, 0x19, 0x15, 0x85);
    row(DYN_ROWS + 1, 6, 0x1a, 0x16, 0x86);
    drop(m);
    c
}

/// The tables as the service opens them in its start: the machines' parameter rows and the machine-type rows.
fn open(c: &FakeCore) -> (RowTable, RowTable) {
    c.as_service(|| {
        (
            RowTable::open(c, dkrt_svc_rows::MACHINE).unwrap(),
            RowTable::open(c, dkrt_svc_rows::TYPES).unwrap(),
        )
    })
}

/// A machine of type `FIRST_DYN` cloned from `clone` with `knobs`, named `long` and `short`, given to the table as `apply` does.
fn fill(c: &FakeCore, clone: u32, long: u32, short: u32, knobs: &[u32]) {
    let (params, types) = open(c);
    unsafe {
        let inf = dkrt_svc_rows::rows_info(c);
        let row = lower(
            c,
            inf,
            &params,
            &Machine {
                clone,
                pos: 3,
                own: 0,
                long: 0x6000,
                short: 0x6100,
                sname: short,
                name: long,
                fields: knobs,
                level: 10,
                names: (long, short),
                knob_codes: knobs,
                placeholder: false,
            },
        );
        types.add_at(c, FIRST_DYN, 1, FIRST_DYN, &row).unwrap();
    }
}

/// The machine's knobs: position 0 is the stock TUNE row, positions 6 and 7 are the machine's two parameters.
const KNOBS: [u32; 8] = [TUNE, 0, 0, 0, 0, 0, DYN_ROWS, DYN_ROWS + 1];

fn rd(c: &FakeCore, at: u32) -> u32 {
    unsafe { c.rd(at) }
}

fn ram(c: &FakeCore, table: usize, ty: u32, index: u32) -> u32 {
    rd(c, RAM[table] + 4 * (ty * 10 + index))
}

#[test]
fn a_machine_row_takes_the_clones_permission_so_the_type_is_offered_on_the_digital_tracks_only() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &KNOBS);
    assert_eq!(rd(&c, NAMES + 8 * FIRST_DYN), LONG);
    assert_eq!(rd(&c, NAMES + 8 * FIRST_DYN + 4), SHORT);
    assert_eq!(
        rd(&c, NAMES + 8 * (FIRST_DYN + 1)),
        0,
        "the next type's name is untouched"
    );
    assert_eq!(rd(&c, PERMIT + 4 * FIRST_DYN) & 0xffff, DIGITAL);
    assert_eq!(
        rd(&c, PERMIT + 4 * (FIRST_DYN + 1)),
        0,
        "another run-time type keeps its own"
    );
    assert_eq!(
        unsafe { c.rd8(PERTYPE + FIRST_DYN) },
        5,
        "the per-type byte of the clone"
    );
    assert_eq!(
        unsafe { c.rd8(PERTYPE + FIRST_DYN + 1) },
        0,
        "the next type's byte is untouched"
    );
}

#[test]
fn a_run_time_types_permit_row_equals_its_clones_and_never_reaches_an_analog_track() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &KNOBS);
    let row = rd(&c, PERMIT + 4 * FIRST_DYN);
    assert_eq!(row, rd(&c, PERMIT + 4 * CLONE), "the clone's whole row");
    // finding 175: the low three bits are the analog classes, the digital machines' mask has none of them, so the stock setter refuses the type on tracks 9 to 12
    assert_eq!(
        row & 0x007,
        0,
        "no analog class: a widened row would let a run-time type onto an analog track"
    );
    assert_ne!(row & DIGITAL, 0, "offered on the digital tracks");
}

#[test]
fn the_page_map_row_lists_the_clones_targets_with_the_machines_parameters_at_the_clones_slots() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &KNOBS);
    let row: std::vec::Vec<u32> = (0..7)
        .map(|i| rd(&c, PAGEMAP + 132 * FIRST_DYN + 4 * i))
        .collect();
    // the none word, the TUNE row (the machine has it too), the two clone parameters replaced by ours at the same slot, the common rows as they were
    assert_eq!(row, [NONE, TUNE, DYN_ROWS, DYN_ROWS + 1, 0x40, 0x41, 0x42]);
    assert_eq!(rd(&c, PAGEMAP + 132 * FIRST_DYN + 4 * 32), NONE);
}

#[test]
fn a_clone_parameter_the_machine_has_no_knob_for_reads_as_none_in_the_page_map() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &[TUNE, 0, 0, 0, 0, 0, DYN_ROWS, 0]);
    assert_eq!(rd(&c, PAGEMAP + 132 * FIRST_DYN + 8), DYN_ROWS);
    assert_eq!(rd(&c, PAGEMAP + 132 * FIRST_DYN + 12), NONE);
}

#[test]
fn the_reverse_maps_answer_the_machines_rows_for_its_type_and_no_other() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &KNOBS);
    // A by the row's slot (first key 0x11), B by the key halfword (0x10), C by the key (0x80)
    assert_eq!(
        [
            ram(&c, 0, FIRST_DYN, 1),
            ram(&c, 0, FIRST_DYN, 8),
            ram(&c, 0, FIRST_DYN, 9)
        ],
        [TUNE, DYN_ROWS, DYN_ROWS + 1]
    );
    assert_eq!(
        [
            ram(&c, 1, FIRST_DYN, 1),
            ram(&c, 1, FIRST_DYN, 5),
            ram(&c, 1, FIRST_DYN, 6)
        ],
        [TUNE, DYN_ROWS, DYN_ROWS + 1]
    );
    assert_eq!(
        [
            ram(&c, 2, FIRST_DYN, 1),
            ram(&c, 2, FIRST_DYN, 5),
            ram(&c, 2, FIRST_DYN, 6)
        ],
        [TUNE, DYN_ROWS, DYN_ROWS + 1]
    );
    let set: std::vec::Vec<u32> = (0..10)
        .map(|i| ram(&c, 0, FIRST_DYN, i))
        .filter(|v| *v != 0)
        .collect();
    assert_eq!(set.len(), 3, "only the knobs' rows");
    assert_eq!(ram(&c, 0, FIRST_DYN + 1, 8), 0, "the next type has none");
    assert_eq!(
        ram(&c, 0, CLONE, 1),
        0,
        "a stock type's map is the firmware's own"
    );
}

#[test]
fn a_released_type_is_the_free_row_again_and_a_placeholder_has_the_words_of_type_0() {
    let c = core();
    fill(&c, CLONE, LONG, SHORT, &KNOBS);
    let (_, types) = open(&c);
    // the table's vacate: every column holds the gap row's words
    assert_eq!(types.release(&c, FIRST_DYN), 0);
    assert_eq!(
        rd(&c, NAMES + 8 * FIRST_DYN),
        rd(&c, NAMES + 8 * (FIRST_DYN - 1))
    );
    assert_eq!(
        rd(&c, PERMIT + 4 * FIRST_DYN),
        rd(&c, PERMIT + 4 * (FIRST_DYN - 1))
    );
    assert!((0..10).all(|i| (0..3).all(|t| ram(&c, t, FIRST_DYN, i) == 0)));
    assert!((0..33).all(|i| rd(&c, PAGEMAP + 132 * FIRST_DYN + 4 * i) == NONE));
    // the placeholder of an absent machine: the names are the row's own buffers, the tables those of type 0, the page map the gap row's, no reverse map
    let (params, types) = open(&c);
    unsafe {
        let inf = dkrt_svc_rows::rows_info(&c);
        let row = lower(
            &c,
            inf,
            &params,
            &Machine {
                clone: 0,
                pos: 0xffff_ffff,
                own: 1,
                long: 1,
                short: 2,
                sname: 0x7100,
                name: 0x7200,
                fields: &[],
                level: 10,
                names: (0x7000, 0x7100),
                knob_codes: &[],
                placeholder: true,
            },
        );
        types.hold(&c, FIRST_DYN, FIRST_DYN, &row).unwrap();
    }
    assert_eq!(rd(&c, NAMES + 8 * FIRST_DYN), 0x7000);
    assert_eq!(
        rd(&c, PERMIT + 4 * FIRST_DYN),
        DIGITAL,
        "the free row has the words of type 0"
    );
    assert!((0..10).all(|i| (0..3).all(|t| ram(&c, t, FIRST_DYN, i) == 0)));
    assert!((0..33).all(|i| rd(&c, PAGEMAP + 132 * FIRST_DYN + 4 * i) == NONE));
    assert_eq!(
        rd(&c, M_ROWS + 64 * FIRST_DYN + 52),
        1,
        "own_dsp 1: reads MISSING"
    );
}

#[test]
fn a_device_without_the_tables_fills_the_names_alone() {
    let c = core();
    let mut t = std::vec![0u32; w::WORDS];
    unsafe {
        let inf = dkrt_svc_rows::rows_info(&c);
        for i in 0..w::WORDS {
            t[i] = iw(inf, i);
        }
    }
    t[w::PAGEMAP] = 0;
    t[w::RAM_A] = 0;
    t[w::RAM_B] = 0;
    t[w::RAM_C] = 0;
    t[w::NAME_STRIDE] = 12; // names of three words: the third is the clone's
    let mut c2 = FakeCore::new();
    c2.set_rows_info(t);
    c2.place_param_blocks(dkrt_svc_rows::image_tables);
    *c2.mem.borrow_mut() = c.mem.borrow().clone();
    c2.mem.borrow_mut().insert(NAMES + 12 * CLONE + 8, 0x99);
    fill(&c2, CLONE, LONG, SHORT, &KNOBS);
    assert_eq!(rd(&c2, NAMES + 12 * FIRST_DYN), LONG);
    assert_eq!(rd(&c2, NAMES + 12 * FIRST_DYN + 8), 0x99);
    assert_eq!(
        rd(&c2, PAGEMAP + 132 * FIRST_DYN),
        0,
        "no page map was written"
    );
    assert_eq!(
        rd(&c2, RAM[0] + 4 * (FIRST_DYN * 10 + 8)),
        0,
        "no reverse map was written"
    );
}

#[test]
fn the_row_has_the_bytes_of_the_columns_the_device_has() {
    let c = core();
    let inf = unsafe { dkrt_svc_rows::rows_info(&c) };
    // the machine row 64, names 8, permit 4, byte 1, page map 132, three maps of 40
    assert_eq!(unsafe { row_bytes(inf) }, 64 + 8 + 4 + 1 + 132 + 120);
    let table = dkrt_svc_rows::machine_types(&c);
    assert_eq!(table.row_bytes(), unsafe { row_bytes(inf) });
}

/// The machine row is 16 words, the first column of the table: the words `rows_info` names (the two names, the knobs and the level after them, the clone, position, own DSP flag and
/// the two name pointers) tile it exactly, and its stride is the descriptor's.
#[test]
fn the_words_rows_info_names_tile_the_machine_row_the_descriptor_gives() {
    let c = core();
    let inf = unsafe { dkrt_svc_rows::rows_info(&c) };
    let table = dkrt_svc_rows::machine_types(&c);
    let stride = table
        .columns()
        .next()
        .expect("the machine row column")
        .stride as usize;
    assert_eq!(stride, 4 * 16);
    assert_eq!(stride, unsafe { iw(inf, w::M_ROW_SIZE) } as usize);
    let knobs = unsafe { iw(inf, w::KNOBS) } as usize;
    let mut taken = [0u8; 16];
    for (word, len) in [
        (w::O_LONG, 1),
        (w::O_SHORT, 1),
        (w::O_F0, knobs + 1),
        (w::O_CLONE, 1),
        (w::O_POS, 1),
        (w::O_OWN, 1),
        (w::O_NAME, 1),
        (w::O_SNAME, 1),
    ] {
        let first = unsafe { iw(inf, word) } as usize / 4;
        for t in &mut taken[first..first + len] {
            *t += 1;
        }
    }
    assert_eq!(taken, [1; 16], "each word of the row is named once");
}
