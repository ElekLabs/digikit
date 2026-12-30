//! A record and the device's `rows_info` words to the row the firmware holds: parameter rows, page rows and the knob words of a machine. Nothing is written here: the firmware's
//! words are only read (the template rows), and `apply` publishes what comes out.
use crate::module_records::record_rules::PARAM_ROLE_AT;
use crate::native_words::NativeSlot;
use crate::registry::{KNOBS, KNOB_PARAM};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::rows::ROW_SLOT;
use dkrt_svc_rows::rows_info::{w, PARAM_RECIPE_WORDS};
use dkrt_svc_rows::{PageRow, ParamRow};

/// Put a parameter row on the word `word` of the sound, which is no knob's: its index in the sound, and no CC and no NRPN (stock numbers its knobs, not this word). The
/// image's recipe says which words of a row follow from the knob (`SPEC`).
///
/// # Safety
/// `inf` is the words of `rows_info`.
#[inline(always)]
unsafe fn on_word(inf: *const u32, row: &mut ParamRow, word: u8) {
    // the recipe's codes of the index, the CC and the NRPN of a knob
    const INDEX: u32 = 0x105;
    const CC: u32 = 0x106;
    const NRPN: u32 = 0x107;
    let mut i = 0;
    while i < PARAM_RECIPE_WORDS.min((iw(inf, w::PF_SIZE) / 4) as usize) {
        let spec = iw(inf, w::SPEC + i);
        if spec == INDEX {
            row.set(i, u32::from(word));
        } else if spec == CC || spec == NRPN {
            row.set(i, u32::MAX);
        }
        i += 1;
    }
}

/// The role whose feel the turn of a parameter record follows: stored after the texts (`KIND_PARAM_V2`); a record written before it names none, and its role is the first
/// role that copies the stock row. `body` is the record's body.
///
/// # Safety
/// `body` is a checked parameter record; `inf` is the words of `rows_info`.
#[inline(always)]
pub unsafe fn param_role(inf: *const u32, body: &[u8]) -> u32 {
    let b = body.as_ptr();
    if body.len() > PARAM_ROLE_AT {
        return rd32(b.add(PARAM_ROLE_AT));
    }
    let mut role = 0u32;
    // the roles below the sample slot, which copies the encoder's row
    let mut i = ROW_SLOT;
    while i > 0 {
        i -= 1;
        if iw(inf, w::P_TPL + i as usize) == rd32(b.add(4)) {
            role = i;
        }
    }
    role
}

/// The table row of a parameter record, with the registry row behind it. `name` and `short` are the addresses the row's texts are published at; `lfo` is false for a parameter
/// that says no (`DK_PARAM_NO_LFO`).
///
/// # Safety
/// As `param_role`; `core` reads the firmware's template rows.
#[inline(always)]
pub unsafe fn param_row<C: CoreApi>(
    core: &C,
    inf: *const u32,
    body: &[u8],
    (name, short): (u32, u32),
    lfo: bool,
) -> ParamRow {
    let b = body.as_ptr();
    let slot = rd32(b.add(8));
    let native = NativeSlot::decode(slot);
    let mut row = dkrt_svc_rows::lower_param_row(
        core,
        inf,
        rd32(b.add(4)),
        // the row of a parameter on a word of the sound is built as for the first knob, and its words that follow from the knob are replaced below
        if native.is_some() {
            iw(inf, w::SLOT_BASE)
        } else {
            slot
        },
        rd32(b.add(12)),
        rd32(b.add(16)),
        rd32(b.add(20)),
        name,
        short,
    );
    if let Some(native) = native {
        on_word(inf, &mut row, native.word);
    }
    lfo_destination(core, inf, &mut row, lfo);
    row
}

/// The word of a table row (+0x24) the stock LFO destination list tests (finding 237): a knob is offered when its bits cover the mask of the LFO. The default glyph's template
/// (DT2) and the on/off template (DN2) hold 0, so a machine knob copying them is never offered. Every knob of a machine is a destination: the row takes the word of the device's
/// fader template (what stock gives a continuous knob: 0x1e00 on the DT2 and DN2, 0xe00 on the Syntakt, which has two LFOs). Only machine rows pass here; effect and send rows keep
/// the word of their own template. A parameter that says no (`allowed` false) holds 0: no LFO's mask is covered.
#[inline(always)]
unsafe fn lfo_destination<C: CoreApi>(
    core: &C,
    inf: *const u32,
    row: &mut ParamRow,
    allowed: bool,
) {
    const DEST_WORD: usize = 9;
    const FADER: usize = 1;
    let size = iw(inf, w::PF_SIZE);
    if (size / 4) as usize <= DEST_WORD {
        return;
    }
    let fader = iw(inf, w::P_TABLE) + iw(inf, w::P_TPL + FADER) * size;
    let word = if allowed {
        core.rd(fader + 4 * DEST_WORD as u32)
    } else {
        0
    };
    row.set(DEST_WORD, word);
}

/// The knob words a record names, `count` of them from `at` in its body: the code of the module's own parameter, or the stock code or value the record gives.
///
/// # Safety
/// The words lie inside the checked record, and every parameter it names is one of `codes`.
#[inline(always)]
pub unsafe fn knob_fields(body: &[u8], at: usize, count: usize, codes: &[u32]) -> [u32; KNOBS] {
    let mut fields = [0u32; KNOBS];
    let mut j = 0;
    while j < count && j < KNOBS {
        let kn = rd32(body.as_ptr().add(at + 4 * j));
        fields[j] = if kn & KNOB_PARAM != 0 {
            codes[(kn & !KNOB_PARAM) as usize]
        } else {
            kn
        };
        j += 1;
    }
    fields
}

/// The page row of a page record: its knobs' codes and slots, the level code, its texts' addresses (`name`, `title`) and the machine type it belongs to.
///
/// # Safety
/// As `knob_fields`, for a checked page record.
#[inline(always)]
pub unsafe fn page_row(
    inf: *const u32,
    body: &[u8],
    codes: &[u32],
    (name, title): (u32, u32),
    machine: u32,
) -> PageRow {
    let b = body.as_ptr();
    let slot_base = iw(inf, w::SLOT_BASE);
    let mut row = PageRow::zeroed(iw(inf, w::PG_ROW_SIZE) as usize);
    let (c0, s0) = (iw(inf, w::PGO_C) as usize, iw(inf, w::PGO_S) as usize);
    let mut j = 0;
    while j < KNOBS {
        let kn = rd32(b.add(4 + 4 * j));
        let known = kn & KNOB_PARAM != 0;
        row.set_at(
            c0 + 4 * j,
            &(if known {
                codes[(kn & !KNOB_PARAM) as usize]
            } else {
                0
            })
            .to_be_bytes(),
        );
        row.set_at(
            s0 + 4 * j,
            &(if known { slot_base + j as u32 } else { 0 }).to_be_bytes(),
        );
        j += 1;
    }
    row.set_at(c0 + 4 * KNOBS, &rd32(b.add(36)).to_be_bytes()); // the level code
    row.set_at(iw(inf, w::PGO_NAME) as usize, &name.to_be_bytes());
    row.set_at(iw(inf, w::PGO_TITLE) as usize, &title.to_be_bytes());
    // the page belongs to its machine from this store on
    row.set_at(iw(inf, w::PGO_MACH) as usize, &machine.to_be_bytes());
    row
}
