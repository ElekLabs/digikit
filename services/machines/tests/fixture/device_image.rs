//! The image of the test device: the words of `rows_info` and the rows the service binds, and the free values a released row may hold.
use super::dyn_first;
use super::probe::{reg, tagged};
use core::ptr::addr_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::profiles::{DN2, ST};
use dkrt_sdk::limits;
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::FakeCore;

pub const P_TABLE: u32 = 0x10_0000;
pub const P_FIRST: u32 = 300;

/// The words of `rows_info` the machines service reads, for the profile of `core.device`, and the voice rows of `dyndsp_info`.
pub const STOCK_PAGE_NAME: u32 = 0x4800_0000;
pub const STOCK_PAGE_TITLE: u32 = 0x4800_0004;
/// The static empty `std::string` representation of the image (`static_empty_rep` of the page registry): the name and title of the gap row behind the last page row, which is the boot
/// value of every reserved page row.
pub const GAP_PAGE_REP: u32 = 0x50_0010;

pub fn image(core: &mut FakeCore) {
    let dn2 = core.device == DN2.id;
    let st = core.device == ST.id;
    let mut t = vec![0u32; w::WORDS];
    t[w::DEVICE] = core.device;
    t[w::M_ROWS] = 0x30_0000;
    t[w::M_ROW_SIZE] = 0x100;
    t[w::M_FIRST] = dyn_first(core.device);
    t[w::M_DYN0] = dyn_first(core.device);
    t[w::M_DYN_N] = limits::MACHINE_ROWS as u32;
    t[w::NAMES] = 0x40_0000;
    t[w::NAME_STRIDE] = 12;
    t[w::PERMIT] = 0x41_0000;
    t[w::PERMIT_STRIDE] = 4;
    t[w::PERTYPE] = 0x42_0000;
    t[w::O_LONG] = 4;
    t[w::O_SHORT] = 8;
    t[w::O_F0] = 0x10;
    t[w::O_CLONE] = 0x40;
    t[w::O_POS] = 0x44;
    t[w::O_OWN] = 0x48;
    t[w::O_SNAME] = 0x4c;
    t[w::P_TABLE] = P_TABLE;
    t[w::P_ROWS] = 0x20_0000;
    t[w::P_ROW_SIZE] = 0x20;
    t[w::P_FIRST] = P_FIRST;
    t[w::P_DYN0] = P_FIRST;
    t[w::P_DYN_N] = limits::PARAM_ROWS as u32;
    t[w::PF_SIZE] = 0x40;
    t[w::P_TEMPLATE_OFF] = 8;
    t[w::EMPTY] = 0x50_0000;
    t[w::SPEC] = 0x100;
    t[w::SPEC + 1] = 0x101;
    t[w::SPEC + 2] = 0x102;
    t[w::KNOBS] = 8;
    t[w::RESERVE_TEMPLATE] = 7;
    t[w::LIST_STOCK] = 0x4700_0000;
    if dn2 {
        // the Digitone II keeps a machine's knobs in page rows
        t[w::SLOT_BASE] = 25;
        t[w::PG_ROWS] = 0x60_0000;
        t[w::PG_ROW_SIZE] = 0x80;
        t[w::PG_FIRST] = 0;
        t[w::PG_DYN0] = 1; // page row 0 is a stock row (the platform's name and title), the reserved rows follow it
        t[w::PG_DYN_N] = limits::PAGE_ROWS as u32;
        t[w::PGO_NAME] = 0;
        t[w::PGO_TITLE] = 4;
        t[w::PGO_C] = 8;
        t[w::PGO_S] = 0x2c;
        t[w::PGO_MACH] = 0x70;
        t[w::PG_FREE] = 0xff;
        // the stock page row below the reserved ones: its name and title are the platform's
        core.mem.borrow_mut().insert(0x60_0000, STOCK_PAGE_NAME);
        core.mem.borrow_mut().insert(0x60_0004, STOCK_PAGE_TITLE);
        // the gap row behind the last reserved row is the boot value of a free page row (`pages.gpg`, as `registry.pages` builds it): the empty string for name and title, no
        // knobs, the track level code after the eight knob codes and no type; every reserved row starts as it
        let mut m = core.mem.borrow_mut();
        // (the last of them, behind the reserved rows, is the gap row itself)
        for k in 0..=limits::PAGE_ROWS as u32 {
            let row = 0x60_0080 + 0x80 * k;
            m.insert(row, GAP_PAGE_REP);
            m.insert(row + 4, GAP_PAGE_REP);
            m.insert(row + 0x28, 10);
            m.insert(row + 0x70, 0xff);
        }
    }
    // the collection's profile (`Profile` of `tests/collection.rs`)
    t[w::P_CLONE] = 3;
    t[w::P_LEVEL] = 10;
    t[w::P_OWN] = dn2 as u32;
    t[w::P_TUNE] = if dn2 { 0 } else { 0xca };
    // only the Digitakt's machine row carries a level code: the Syntakt's knobs are all free for a module
    t[w::P_LEVEL_CODE] = if dn2 || st { 0 } else { 0xd1 };
    t[w::P_LEVEL_KNOB] = if dn2 || st { 0 } else { 7 };
    t[w::P_NSLOTS] = match (dn2, st) {
        (true, _) => 8,
        (_, true) => 7,
        _ => 6,
    };
    let slots: [u32; 8] = if dn2 {
        [1, 2, 4, 5, 6, 0, 3, 7]
    } else if st {
        [1, 2, 3, 4, 5, 6, 7, 0]
    } else {
        [1, 2, 4, 5, 6, 7, 0, 0]
    };
    t[w::P_SLOTS..w::P_SLOTS + 8].copy_from_slice(&slots);
    let tpl: [u32; 6] = if dn2 {
        [0xd5, 0xd7, 0x47, 0xdd, 0xee, 0xd5]
    } else {
        [0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb]
    };
    t[w::P_TPL..w::P_TPL + 6].copy_from_slice(&tpl);
    core.set_rows_info(t);
    core.place_param_blocks(dkrt_svc_rows::image_tables);
    // the per-type tables of the firmware hold the free row's words for every type, and the clone's (type 3) are other: a machine's rows take the clone's words,
    // and a release gives the free row's back
    {
        let mut m = core.mem.borrow_mut();
        for t in 0..256u32 {
            let clone = t == 3;
            m.insert(0x40_0000 + 12 * t + 8, if clone { 0x99 } else { 0x77 }); // the names table: word 2 of each entry
            m.insert(0x41_0000 + 4 * t, if clone { 0x55 } else { 0x11 }); // the permit table
        }
        // the gap row of the machine rows (the row before the first run-time type) is what a free row holds: the level field 10, the empty name, no clone and position -1;
        // every row of the table starts as it, as the image's free rows are built at boot
        // (the machine row of type `M_FIRST` lies at `M_ROWS`, and `M_FIRST` is the first run-time type here)
        let size = 0x100u32;
        let gap = 0x30_0000 - size;
        for off in (0..size).step_by(4) {
            m.insert(gap + off, 0);
        }
        m.insert(gap + 0x10 + 4 * 8, 10); // the level, the field after the eight knobs
        m.insert(gap + 0x44, 0xffff_ffff); // the position
        m.insert(gap, 0x50_0000); // the name
        m.insert(gap + 0x4c, 0x50_0000); // the short name
        for k in 0..limits::MACHINE_ROWS as u32 {
            for off in (0..size).step_by(4) {
                let v = m.get(&(gap + off)).copied().unwrap_or(0);
                m.insert(0x30_0000 + k * size + off, v);
            }
        }
        for word in 0..64u32 {
            // the per-type bytes: 1 for every type, 5 for type 3
            let byte = |t: u32| if t == 3 { 5u32 } else { 1 };
            m.insert(
                0x42_0000 + 4 * word,
                (0..4).fold(0, |v, i| v << 8 | byte(4 * word + i)),
            );
        }
    }
    // `dyndsp_info`: the voice rows start at row 2 of the DSP's table and four are free
    core.set_dyndsp(0x10_0000, 2, 4);
}

/// The words that differ from the start after a release, with the value each may hold (`remove` gives a row back as a gap row, which the start state of this
/// image does not hold; any other value, such as the one the module wrote, is a leftover). The offsets are those of `image`:
/// - machine row (`0x30_0000`, 0x100 bytes): the name (0) is the empty firmware string; the long and short text (4, 8) are the representations of the row's MISSING
///   texts (`rep_long`, `rep_short` of the registry state: an absent module reads MISSING while the sticky map holds its number, E5d); the short name (0x4c) is the
///   row's own MISSING short text (`s.mach_short`); own_dsp (0x48) is 1 (the DSP gets the row's own number, which no engine has); word 0x30 after the eight knob codes (`O_F0 + 4 * KNOBS`) is the track level code 10; the position in the list (0x44) is not written by
///   `remove` and is no order in a hidden row (any value);
/// - names table (`0x40_0000`, 12 bytes per type), the types of the module rows: tab and title are the row's MISSING texts (`s.mach_name`, `s.mach_short`);
/// - parameter registry row (`0x20_0000`, 0x20 bytes): name and short are the empty string, the template (8) is `RESERVE_TEMPLATE`, the slot (0xc) is `SLOT_BASE`;
/// - a Digitone II page row (`0x60_0080`, 0x80 bytes, after the stock row 0) is not here: a release gives back the gap row behind the last, the boot value of every reserved row.
pub fn kept(core: &FakeCore, addr: u32, value: u32) -> bool {
    const EMPTY: u32 = 0x50_0000;
    let in_rows = |base: u32, size: u32, n: usize| {
        (addr >= base && ((addr - base) / size) < n as u32).then(|| (addr - base) % size)
    };
    if let Some(off) = in_rows(0x30_0000, 0x100, limits::MACHINE_ROWS) {
        let s = &reg().s;
        let inside =
            |base: usize, size: usize| value >= tagged(base) && value < tagged(base) + size as u32;
        return match off {
            0 => value == EMPTY,
            0x4c => inside(
                addr_of!(s.mach_short).addr(),
                core::mem::size_of_val(&s.mach_short),
            ),
            0x48 => value == 1,
            4 => inside(
                addr_of!(s.rep_long).addr(),
                core::mem::size_of_val(&s.rep_long),
            ),
            8 => inside(
                addr_of!(s.rep_short).addr(),
                core::mem::size_of_val(&s.rep_short),
            ),
            0x30 => value == 10,
            0x44 => true,
            _ => false,
        };
    }
    if let Some(off) = in_rows(0x20_0000, 0x20, limits::PARAM_ROWS) {
        return match off {
            0 | 4 => value == EMPTY,
            8 => value == 7,
            0xc => value == 25,
            _ => false,
        };
    }
    let names = 0x40_0000 + 12 * dyn_first(core.device);
    if let Some(off) = in_rows(names, 12, limits::MACHINE_ROWS) {
        let s = &reg().s;
        let inside =
            |base: usize, size: usize| value >= tagged(base) && value < tagged(base) + size as u32;
        return match off {
            0 => {
                value == EMPTY
                    || inside(
                        addr_of!(s.mach_name).addr(),
                        core::mem::size_of_val(&s.mach_name),
                    )
            }
            4 => {
                value == EMPTY
                    || inside(
                        addr_of!(s.mach_short).addr(),
                        core::mem::size_of_val(&s.mach_short),
                    )
            }
            _ => false,
        };
    }
    false
}
