//! The image the effect pages are bound to, what the service holds of it, and the words the suite compares.
use core::ptr::addr_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::{FXW_P0, FXW_PC, FX_FREE_PC, FX_ROW_WORDS, MAX_FX, MIX_ONE, WIN_FX};
use dkrt_svc_fx::effects::Row;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image::{self, DeviceFacts};
use dkrt_test_support::{subject, FakeCore};
/// The pc word of each of the four effect rows of the image (`image` gives `dynfx_info` first row 6): the word that skips a row.
pub const ENABLE: [(u32, u32, u32); 4] = [
    (WIN_FX, FX_ROW_WORDS * 6 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 7 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 8 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 9 + FXW_PC, FX_FREE_PC),
];

/// The memory words that differ from the start after a release, on purpose (each a free value of the service):
/// - the name and title words of a page row (offsets 0 and 4): they point to the service's empty string, so no word of the row points to the effect that left.
pub fn kept(core: &FakeCore, addr: u32, _value: u32) -> bool {
    if parked(core, addr, _value) {
        return true;
    }
    let rows = DevAddr::of_static(addr_of!(image::DKRT_FXP_ROWS)).get();
    if addr >= rows && addr < rows + 0x2c * MAX_FX as u32 && matches!((addr - rows) % 0x2c, 0 | 4) {
        return true;
    }
    false
}

/// The words the kit hooks read for a row that has no placed effect now (its ID and defaults stay for a kit the firmware makes while it is away). The fake names a memory
/// word by its address rounded down to four bytes, and two rows' IDs share a word: the half of a row with an effect must hold that effect's ID.
pub fn parked(core: &FakeCore, addr: u32, value: u32) -> bool {
    let ids = DevAddr::of_static(addr_of!(image::DKRT_FXP_IDS)).get();
    let defs = DevAddr::of_static(addr_of!(image::DKRT_FXP_DEFS)).get();
    let _ = core;
    let rows: std::vec::Vec<(bool, u32)> = subject::<Fx, _>(|fx| {
        (0..MAX_FX)
            .map(|k| (fx.effects().row(k).module().is_some(), fx.knobs().id(k)))
            .collect()
    });
    let free = |k: usize| !rows[k].0;
    if addr >= defs && addr < defs + 16 * MAX_FX as u32 {
        return free(((addr - defs) / 16) as usize);
    }
    // the halves of the word that are IDs of a row
    let in_word = (0..MAX_FX).filter(|k| (ids + 2 * *k as u32) & !3 == addr);
    let mut any_free = false;
    for k in in_word {
        let half = if (ids + 2 * k as u32) & 2 == 0 {
            value >> 16
        } else {
            value & 0xffff
        };
        if free(k) {
            any_free = true;
        } else if half != rows[k].1 {
            return false;
        }
    }
    any_free
}

/// What the effect pages do while an effect runs: a changed knob queues the new value on the link (`link_set`) for the row of the effect. For each row a module
/// owns, one live value on its first parameter word.
pub const LIVE: Option<fn(&FakeCore)> = Some(|core| unsafe {
    for k in 0..MAX_FX {
        if subject::<Fx, _>(|fx| fx.effects().row(k).module().is_some()) {
            let slot =
                dkrt_svc_fx::image::fx_slot(core, k, FXW_P0).expect("the image has effect rows");
            core.link_set(slot, 0x3f00_0000);
        }
    }
});

/// The facts of the test device: 3 page rows, 32 values (the value index of word `j` of effect row `k` is `8k + j`), 2 send cells; `kit` is the address of the kit pointer cell.
pub fn facts(kit: u32, cells: u32, track_page: u32) -> DeviceFacts {
    let mut value_indices = [0u8; 32];
    for (i, v) in value_indices.iter_mut().enumerate() {
        *v = i as u8;
    }
    DeviceFacts {
        device: 1,
        page_first: 14,
        slots: 3,
        array_off: 0x14,
        values_n: 32,
        kit_ptr: kit,
        send_cells: cells,
        knob_block: 2,
        send_block: 3,
        track_page,
        value_indices,
        sound_off: SOUND_OFF,
        sound_stride: SOUND_STRIDE,
        send_index: SEND_INDEX,
        ..Default::default()
    }
}

/// `rows_info` (the parameter table, the blocks of the effect knobs from code 40 and of the send knobs from code 90), the `dynfx_info` the DSP rows come from, and the table of the
/// effect pages bound from the test device's facts.
pub fn image(core: &mut FakeCore) {
    image_with_cells(core, 2, 13);
}

/// The same image with a send page of no cells: every send is refused.
pub fn image_no_cells(core: &mut FakeCore) {
    image_with_cells(core, 0, 13);
}

/// The same image on a device without a send page (no track FX page).
pub fn image_no_send(core: &mut FakeCore) {
    image_with_cells(core, 0, 0);
}

pub fn image_with_cells(core: &mut FakeCore, cells: u32, track_page: u32) {
    image_of(core, rows_info(), &facts(0, cells, track_page));
}

/// The `rows_info` words of the test image.
pub fn rows_info() -> Vec<u32> {
    let mut d = vec![0u32; 110];
    d[dkrt_svc_rows::rows_info::w::P_TABLE] = 0x10000;
    d[dkrt_svc_rows::rows_info::w::PF_SIZE] = 0x40;
    d[dkrt_svc_rows::rows_info::w::P_ROWS] = 0x20000;
    d[dkrt_svc_rows::rows_info::w::P_ROW_SIZE] = 0x20;
    d[dkrt_svc_rows::rows_info::w::P_FIRST] = 0;
    d[dkrt_svc_rows::rows_info::w::P_TEMPLATE_OFF] = 8;
    d
}

/// The image with the words `rows` and the facts `facts`.
pub fn image_of(core: &mut FakeCore, rows: Vec<u32>, facts: &DeviceFacts) {
    core.set_rows_info(rows);
    core.set_rows_blocks(&[(2, 40, 24, 0x75), (3, 90, 2, 0x75)]);
    core.place_param_blocks(dkrt_svc_rows::param_blocks);
    core.set_dynfx(6, 4);
    unsafe { assert_eq!(image::PageTable.bind_facts(core, facts), dkrt_sdk::OK) };
}

/// The service's own view: the DSP rows in use, the pages and their owners, the send cells.
pub fn state(core: &FakeCore) -> Vec<u32> {
    subject::<Fx, _>(|fx| {
        let (reserved, used) = unsafe { dkrt_svc_fx::pages::Pages::counts(core, fx.effects()) };
        let mut v = vec![reserved, used, fx.sends().used()];
        for k in 0..4 {
            let (page, held) = match fx.effects().row(k) {
                Row::Loaded(e) => (e.module().byte(), e.module().byte()),
                Row::Claimed { module } => (0, module.byte()),
                Row::Free => (0, 0),
            };
            v.push(page as u32);
            v.push(held as u32);
        }
        v
    })
}

/// The words the service publishes for each effect row, as bytes: the loader's rows of the effect chain that the contract compares before a load and after the unload.
pub fn dsp_rows_bytes() -> Vec<u8> {
    subject::<Fx, _>(|fx| {
        let d = fx.dsp();
        let mut words = Vec::new();
        for k in 0..MAX_FX {
            words.push(u32::from(d.published(k)));
            words.extend([d.pc(k), d.route(k), d.flags(k)]);
            words.extend(d.desc_state_mix(k));
            words.extend(d.par(k));
            words.extend(d.amt(k));
        }
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    })
}

/// The bytes of `dsp_rows_bytes` that differ from the start after a release, on purpose: the MIX word of a released effect row is 1.0f (`MIX_ONE`, the mix of a row without a
/// page; the start state holds 0 because no row was ever released). The MIX word is the third of the three words after the four of a row's start.
pub fn kept_rows(_core: &FakeCore, at: usize, value: u8) -> bool {
    pub const ROW_WORDS: usize = 1 + 3 + 3 + 8 + 4;
    let word = at / 4 % ROW_WORDS;
    word == 1 + 3 + 2 && value == MIX_ONE.to_le_bytes()[at % 4]
}

/// The 16 Sound objects of a kit object: track `t` starts at `SOUND_OFF + t * SOUND_STRIDE`, its array at 0x14 into it, and send cell `c` is its halfword `SEND_INDEX[c]`.
pub const SOUND_OFF: u32 = 0x400;
pub const SOUND_STRIDE: u32 = 0x100;
pub const SEND_INDEX: [u32; 2] = [5, 6];

pub const KIT_CELL: u32 = 0x7000;
pub const KIT_A: u32 = 0x4000_1000;
pub const KIT_B: u32 = 0x4000_3000;

/// The live kit in the image: the cell `KIT_CELL` is the kit pointer cell of the effect pages, and word `j` of effect row `k` lives at array index `8k + j`.
pub fn with_kit(core: &mut FakeCore) {
    unsafe {
        assert_eq!(
            image::PageTable.bind_facts(core, &facts(KIT_CELL, 2, 13)),
            dkrt_sdk::OK
        )
    };
}

/// `image` with a live kit.
pub fn image_with_kit(core: &mut FakeCore) {
    image(core);
    with_kit(core);
}

/// The array of a live kit object.
pub fn kit_array(kit: u32) -> u32 {
    kit + 0x14
}
