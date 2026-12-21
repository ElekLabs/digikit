//! The service contract suite (`dkrt_test_support::contract`) for the fx service on both profiles. The call lists below stand for the shared fixtures
//! `tests/fixtures/modules/dyn-fx-gain` and `dyn-fx-gain-b`: each makes the builder calls of its `src/module.c` through the owner's builder (`build::*` below reaches the owner that the
//! suite's driver started).
//! The parts the file adopts are read from the row its own `service!` call declares (the file's source is compiled in by path).
use core::ptr::addr_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{
    FXW_AMT0, FXW_P0, FXW_PC, FXW_ROUTE, FX_FREE_PC, FX_ROW_WORDS, MAX_FX, MIX_ONE, WIN_FX,
};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::{ALL, DT2};
use dkrt_sdk::records::{KINDS_FX, KIND_EFFECT, SERVICE_EFFECT};
use dkrt_svc_fx::declared::{ROUTE_MASTER, ROUTE_SEND};
use dkrt_svc_fx::effects::Row;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image::{self, DeviceFacts};
use dkrt_test_support::contract::{
    locked, Dsp, Fixture, Init, Late, Lifecycle, Module, ParkedKnobs, Rows,
};
use dkrt_test_support::{provider_contract, subject, FakeCore, Provided, Recipe, RowBuilder};

// the core imports of the file's code (no runtime is linked)
// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
pub mod file;
pub use file::{builder, DK_SVC_OWNER};

/// The parts the file adopts, read from the row its `service!` call declares.
struct FxRecipe;

impl Recipe for FxRecipe {
    const VACATES_ON_DETACH: bool = true;
    type P = Fx;
    const NAME: &'static str = "fx";
    fn parts(b: RowBuilder<Fx>) -> RowBuilder<Fx> {
        use dkrt_abi::provider::{
            check, PartLookup, DESCRIBE_NEWEST, DSP_NEWEST, PART_DESCRIBE, PART_DSP, PART_QUERY,
            PART_RECORDS, PART_TICK, QUERY_NEWEST, RECORDS_NEWEST, TICK_NEWEST,
        };
        // SAFETY: the row is a static of this binary
        let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
        let has = |tag, newest| matches!(row.part(tag, newest), PartLookup::Found { .. });
        assert!(
            has(PART_RECORDS, RECORDS_NEWEST)
                && has(PART_DSP, DSP_NEWEST)
                && has(PART_TICK, TICK_NEWEST)
                && has(PART_DESCRIBE, DESCRIBE_NEWEST)
                && !matches!(row.part(PART_QUERY, QUERY_NEWEST), PartLookup::Found { .. }),
            "the file adopts the four parts this recipe builds and no Query part"
        );
        b.records(&KINDS_FX).dsp().tick().describe()
    }
}

/// The builder calls of a module's `init`, on the owner that the suite's driver started.
mod build {
    use super::*;

    pub unsafe fn add_fx(
        core: &FakeCore,
        ctx: *mut u8,
        index: u32,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| fx.builder().add_fx(core, ctx, index, name, short))
    }

    pub unsafe fn fx_add_page(
        core: &FakeCore,
        f: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| fx.builder().fx_add_page(core, f, name, short))
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn page_add_fx_param(
        core: &FakeCore,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        kind: u32,
        min: f32,
        max: f32,
        def: f32,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| {
            fx.builder()
                .page_add_fx_param(core, p, name, short, kind, min, max, def)
        })
    }

    pub fn param_glyph(core: &FakeCore, p: *mut u8, glyph: u32) {
        subject::<Fx, _>(|fx| fx.builder().param_glyph(core, p, glyph))
    }

    pub fn fx_routes(core: &FakeCore, f: *mut u8, allowed: u32, def: u32) {
        subject::<Fx, _>(|fx| fx.builder().fx_routes(core, f, allowed, def))
    }

    pub fn fx_mix(core: &FakeCore, f: *mut u8, def: u32) {
        subject::<Fx, _>(|fx| fx.builder().fx_mix(core, f, def))
    }
}

/// The effect ids of the keys tables of the two modules (what `DK_FX_ID_GAIN` is the index of).
const ID_A: u32 = 0x0000_1001;
const ID_B: u32 = 0x0000_1002;
/// The parameter code that has a glyph of the effect pages' table, among the codes of the first page words (the test finds it by asking each).
fn glyph_code() -> Option<(u32, u32)> {
    (0..0x400).find_map(|code| dkrt_svc_fx::knobs::glyph_entry(code).map(|e| (code, e.glyph)))
}

/// `dyn_fx_gain` whose GAIN knob has a glyph.
fn glyph_fx(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain\0"), c(b"GAN\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain\0"), c(b"GAN\0"));
        let k = build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
        build::param_glyph(i.core, k, 0x7000);
    }
}

/// The first of the four effect ids of the module that is refused while its records apply.
const ID_L1: u32 = 0x0000_1003;
const DK_PERCENT: u32 = 1;

fn c(s: &'static [u8]) -> *const u8 {
    assert_eq!(s.last(), Some(&0));
    s.as_ptr()
}

/// `tests/fixtures/modules/dyn-fx-gain/src/module.c`: the effect `gain` (index 0), its page and the GAIN knob, default 0.5; the effect runs on the master.
fn dyn_fx_gain(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain\0"), c(b"GAN\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain\0"), c(b"GAN\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
    }
}

/// `tests/fixtures/modules/dyn-fx-gain-b/src/module.c`: the same effect with MIX 64 and the default 0.25.
fn dyn_fx_gain_b(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::fx_mix(i.core, fx, 64);
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.25,
        );
    }
}

/// The effect of `a` for another module key set: the key of `a`, other names, MIX, default and routes (master and send, default send), so the send cells and the
/// page of the effect hold other words.
fn fx_alt(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::fx_mix(i.core, fx, 32);
        build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
        let p = build::fx_add_page(i.core, fx, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Level\0"),
            c(b"LVL\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.75,
        );
    }
}

/// Four effects and four DSP rows, where the image has page rows for three (`image`: `PAGES`): the first three pages are written, the fourth effect finds no page row,
/// which `apply` refuses (`E_PAGE_FULL`).
fn four_effects(i: &mut Init) {
    effects(i, 4);
}

/// The same with three effects: all of them find a page row.
fn three_effects(i: &mut Init) {
    effects(i, 3);
}

/// A module with four DSP rows and `n` effects with a page each.
fn four_rows(init: fn(&mut Init)) -> Module {
    Module {
        dsp: Dsp {
            fxs: 4,
            salt: 1,
            ..Dsp::default()
        },
        ..module(3, keys_four, init, 1)
    }
}

fn effects(i: &mut Init, n: u32) {
    unsafe {
        for n in 0..n {
            let fx = build::add_fx(i.core, i.ctx(), n, c(b"Late Gain\0"), c(b"LAT\0"));
            let p = build::fx_add_page(i.core, fx, c(b"Late Gain\0"), c(b"LAT\0"));
            build::page_add_fx_param(
                i.core,
                p,
                c(b"Gain\0"),
                c(b"GAIN\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
}

/// The pc word of each of the four effect rows of the image (`image` gives `dynfx_info` first row 6): the word that skips a row.
const ENABLE: [(u32, u32, u32); 4] = [
    (WIN_FX, FX_ROW_WORDS * 6 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 7 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 8 + FXW_PC, FX_FREE_PC),
    (WIN_FX, FX_ROW_WORDS * 9 + FXW_PC, FX_FREE_PC),
];

/// The memory words that differ from the start after a release, on purpose (each a free value of the service):
/// - the name and title words of a page row (offsets 0 and 4): they point to the service's empty string, so no word of the row points to the effect that left;
/// - the entries of the page list buffer at or past the count in the count cell: the buffer is not cleared, the count says how many entries are in it (the test
///   image has no stock entries, so the cell holds the number of entries).
fn kept(core: &FakeCore, addr: u32, _value: u32) -> bool {
    let rows = addr_of!(image::DKRT_FXP_ROWS) as u32;
    if addr >= rows && addr < rows + 0x2c * MAX_FX as u32 && matches!((addr - rows) % 0x2c, 0 | 4) {
        return true;
    }
    let list = addr_of!(image::DKRT_FXP_LIST_BUF) as u32;
    let count = unsafe { core.rd(addr_of!(image::DKRT_FXP_COUNT) as u32) };
    addr >= list + 4 * count && addr < list + 4 * 8
}

/// What the effect pages do while an effect runs: a changed knob queues the new value on the link (`link_set`) for the row of the effect. For each row a module
/// owns, one live value on its first parameter word.
const LIVE: Option<fn(&FakeCore)> = Some(|core| unsafe {
    for k in 0..MAX_FX {
        if subject::<Fx, _>(|fx| fx.effects().row(k).module().is_some()) {
            let slot =
                dkrt_svc_fx::image::fx_slot(core, k, FXW_P0).expect("the image has effect rows");
            core.link_set(slot, 0x3f00_0000);
        }
    }
});

fn keys_of(id: u32) -> KeysCopy {
    let mut k = KeysCopy::empty();
    k.add_key(SERVICE_EFFECT, KIND_EFFECT, id).unwrap();
    k
}
fn keys_a() -> KeysCopy {
    keys_of(ID_A)
}
fn keys_b() -> KeysCopy {
    keys_of(ID_B)
}
fn keys_four() -> KeysCopy {
    let mut k = keys_of(ID_L1);
    for i in 1..4 {
        k.add_key(SERVICE_EFFECT, KIND_EFFECT, ID_L1 + i).unwrap();
    }
    k
}
/// A keys table without the effect's row: `init` names an effect index the table does not have, which the commit refuses.
fn keys_none() -> KeysCopy {
    KeysCopy::empty()
}

/// The facts of the test device: 3 page rows, 32 values (the value index of word `j` of effect row `k` is `8k + j`), 2 send cells; `kit` is the address of the kit pointer cell.
fn facts(kit: u32, cells: u32, track_page: u32) -> DeviceFacts {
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
        mark_index: 70,
        send_cells: cells,
        knob_block: 2,
        send_block: 3,
        track_page,
        store_off: 0x80,
        value_indices,
        ..Default::default()
    }
}

/// `rows_info` (the parameter table, the blocks of the effect knobs from code 40 and of the send knobs from code 90), the `dynfx_info` the DSP rows come from, and the table of the
/// effect pages bound from the test device's facts.
fn image(core: &mut FakeCore) {
    image_with_cells(core, 2, 13);
}

/// The same image with a send page of no cells: every send is refused.
fn image_no_cells(core: &mut FakeCore) {
    image_with_cells(core, 0, 13);
}

/// The same image on a device without a send page (no track FX page).
fn image_no_send(core: &mut FakeCore) {
    image_with_cells(core, 0, 0);
}

fn image_with_cells(core: &mut FakeCore, cells: u32, track_page: u32) {
    let mut d = vec![0u32; 110];
    d[dkrt_svc_rows::rows_info::w::P_TABLE] = 0x10000;
    d[dkrt_svc_rows::rows_info::w::PF_SIZE] = 0x40;
    d[dkrt_svc_rows::rows_info::w::P_ROWS] = 0x20000;
    d[dkrt_svc_rows::rows_info::w::P_ROW_SIZE] = 0x20;
    d[dkrt_svc_rows::rows_info::w::P_FIRST] = 0;
    d[dkrt_svc_rows::rows_info::w::P_TEMPLATE_OFF] = 8;
    core.set_rows_info(d);
    core.set_rows_blocks(&[(2, 40, 24, 0x75), (3, 90, 2, 0x75)]);
    core.place_param_blocks(dkrt_svc_rows::param_blocks);
    core.set_dynfx(6, 4);
    unsafe {
        assert_eq!(
            image::PageTable.bind_facts(core, &facts(0, cells, track_page), [0, 0]),
            dkrt_sdk::OK
        )
    };
}

/// The service's own view: the DSP rows in use, the pages and their owners, the send cells.
fn state(core: &FakeCore) -> Vec<u32> {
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
fn dsp_rows_bytes() -> Vec<u8> {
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
fn kept_rows(_core: &FakeCore, at: usize, value: u8) -> bool {
    const ROW_WORDS: usize = 1 + 3 + 3 + 8 + 4;
    let word = at / 4 % ROW_WORDS;
    word == 1 + 3 + 2 && value == MIX_ONE.to_le_bytes()[at % 4]
}

fn module(sel: u32, keys: fn() -> KeysCopy, init: fn(&mut Init), salt: u32) -> Module {
    Module {
        sel,
        keys,
        groups: &[],
        init,
        dsp: Dsp {
            fxs: 1,
            salt,
            ..Dsp::default()
        },
    }
}

fn fixture(device: u32) -> Fixture {
    fixture_with(device, image)
}

fn fixture_with(device: u32, image: fn(&mut FakeCore)) -> Fixture {
    Fixture {
        name: "dyn-fx-gain",
        device,
        service: dkrt_sdk::records::SERVICE_EFFECT,
        kinds: &KINDS_FX,
        image,
        state,
        a: module(0, keys_a, dyn_fx_gain, 1),
        b: module(1, keys_b, dyn_fx_gain_b, 3),
        a2: module(0, keys_a, fx_alt, 2),
        enable: &ENABLE,
        parks_rows: false,
        kept,
        // the fx rows are the service's own table, not the loader's `DspState`: nothing of the loader's state is kept
        kept_dsp: |_, _, _| false,
        rows: Rows {
            bytes: dsp_rows_bytes,
            kept: kept_rows,
            ..Rows::NONE
        },
        absent_rows: None,
        // the route of an effect is a setting of the FX ROUTING popup; a module load never writes one
        live: LIVE,
        stateless: false,
        salt_same: &[("settings", "a load writes no setting")],
        bad: module(2, keys_none, dyn_fx_gain, 1),
        bad_late: Some(Late {
            bad: four_rows(four_effects),
            same_but_ok: four_rows(three_effects),
            // four DSP rows are all the image has: nothing fits beside B
            beside_b: false,
        }),
        rules: true,
        parked_knobs: Some(parked_knobs()),
        survives: None,
    }
}

#[test]
fn the_fx_service_passes_the_contract_on_every_device_with_a_dsp() {
    for p in ALL.iter().filter(|p| p.dyn_types > 0) {
        provider_contract::<FxRecipe>(&fixture(p.id));
    }
}

/// The kit hooks read the default raw values of each effect row from `DKRT_FXP_DEFS`: after the unload of an effect the row's defaults are 0, not the defaults of the
/// effect that left (found by the contract suite: `remove` published the table before it cleared the defaults).
#[test]
fn an_unloaded_effect_leaves_no_defaults_in_the_table_of_the_kit_hooks() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the table's words as the firmware sees them: the halfwords the service wrote through the core
    let defs = || -> Vec<i32> {
        let at = addr_of!(image::DKRT_FXP_DEFS) as u32;
        (0..64)
            .map(|i| unsafe { l.core.rd16(at + 2 * i) })
            .collect()
    };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert!(
        defs().iter().any(|d| *d != 0),
        "the effect's defaults are in the table"
    );
    l.unload(0);
    assert!(
        defs().iter().all(|d| *d == 0),
        "the defaults of the unloaded effect are gone"
    );
}

/// After an unload the name and title words of the effect's page row point to the service's empty string, not to the strings of the effect that left.
#[test]
fn an_unloaded_effect_page_row_points_to_the_empty_string() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let rows = addr_of!(image::DKRT_FXP_ROWS) as u32;
    let words = || unsafe { (FwMem::rd(&l.core, rows), FwMem::rd(&l.core, rows + 4)) };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let (tab, title) = words();
    let empty = addr_of!(image::DKRT_FXP_EMPTY) as u32 + 12;
    assert!(
        tab != empty && title != empty,
        "a loaded page has its strings"
    );
    l.unload(0);
    assert_eq!(words(), (empty, empty));
    // the string is what `make_rep` writes for "": length 0, capacity 0, refcount 0xffffffff (all big-endian words), then the NUL
    // `make_rep` writes the buffer in the host's memory (the static itself), not through the core
    let at = addr_of!(image::DKRT_FXP_EMPTY) as *const u8;
    assert_eq!(
        at as usize % 4,
        0,
        "make_rep writes words: the buffer is aligned"
    );
    assert_eq!(empty, at as usize as u32 + 12);
    let word = |off: usize| unsafe { dkrt_abi::mem::rd32(at.add(off)) };
    assert_eq!((word(0), word(4), word(8)), (0, 0, 0xffff_ffff));
    assert_eq!(unsafe { *at.add(12) }, 0);
}

/// The page row of a loaded effect holds the nine parameter codes (the knob at position 0, MIX on the level slot, nothing between) and the parameter records of its two
/// knobs hold the value index, the raw range and the default (host successor of the code and record checks of the `fx-pages` device test).
#[test]
fn a_loaded_effect_page_row_holds_its_codes_and_the_parameter_records_of_its_knobs() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let rows = addr_of!(image::DKRT_FXP_ROWS) as u32;
    let codes: Vec<u32> = (0..9)
        .map(|i| unsafe { FwMem::rd(&l.core, rows + 8 + 4 * i) })
        .collect();
    let first = 40; // the effect knob block of `image`
    assert_eq!(
        codes,
        [first, 0, 0, 0, 0, 0, 0, 0, first + 7],
        "GAIN at knob A, empty B to H, MIX at LEVEL"
    );
    // the knob of a code: the mirror word of its parameter record (the value index of the knob) and the minimum, maximum and default of its registry row
    let record = |code: u32| -> Vec<u32> {
        let mirror = unsafe { FwMem::rd(&l.core, 0x10000 + 0x40 * code + 4) };
        let reg = 0x20000 + 0x20 * code + 8;
        let mut v = vec![mirror];
        v.extend((1..4).map(|i| unsafe { FwMem::rd(&l.core, reg + 4 * i + 4) }));
        v
    };
    assert_eq!(
        record(first),
        [0, 0, 0x7f00, 0x3200],
        "GAIN mirror, range, default"
    );
    assert_eq!(
        record(first + 7),
        [7, 0, 0x7f00, 0x7f00],
        "MIX mirror, range, default"
    );
}

/// The id of a device with a DSP (the facts of the test device are the same for all).
fn any_dsp_device() -> u32 {
    ALL.iter()
        .find(|p| p.dyn_types > 0)
        .expect("a device with a DSP")
        .id
}

/// `tests/fixtures/modules/dyn-fx-gain-bipolar/src/module.c`: one signed knob, BIAS from -64 to +63, with the default `def`.
fn signed_knob(i: &mut Init, def: f32) {
    const DK_BIPOLAR: u32 = 2;
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain Bipolar\0"), c(b"GBP\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain Bipolar\0"), c(b"GBP\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Bias\0"),
            c(b"BIAS\0"),
            DK_BIPOLAR,
            -64.0,
            63.0,
            def,
        );
    }
}
fn dyn_fx_gain_bipolar(i: &mut Init) {
    signed_knob(i, 0.0);
}
fn signed_knob_at_the_bottom(i: &mut Init) {
    signed_knob(i, -64.0);
}
fn signed_knob_at_the_top(i: &mut Init) {
    signed_knob(i, 63.0);
}

/// A signed knob (display kind bipolar, -64 .. +63) lowers to the raw range 0 .. 0x7f00 of the kit's array with its default in the middle: the declared default 0 is raw
/// 0x4000, the ends -64 and +63 are 0 and 0x7f00. The float range of the knob (minimum and span) is what the page hands the DSP as the float word. MIX starts at the
/// declared wet default (127 * 256 = 0x7f00). Host successor of the raw `0x4000` default read by the `fx-bipolar` device test.
#[test]
fn a_signed_knob_lowers_to_the_range_0_to_7f00_with_its_default_in_the_middle() {
    let _g = locked();
    let f = fixture(any_dsp_device());
    for (init, def_raw) in [
        (dyn_fx_gain_bipolar as fn(&mut Init), 0x4000),
        (signed_knob_at_the_bottom, 0),
        (signed_knob_at_the_top, 0x7f00),
    ] {
        let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
        let m = module(0, keys_a, init, 1);
        assert_eq!(l.load(0, &m), dkrt_sdk::OK);
        let rows = addr_of!(image::DKRT_FXP_ROWS) as u32;
        let first = 40; // the effect knob block of `image`
        let code = |at: u32| unsafe { FwMem::rd(&l.core, rows + 8 + 4 * at) };
        assert_eq!(
            [code(0), code(8)],
            [first, first + 7],
            "BIAS at knob A, MIX at LEVEL"
        );
        let record = |code: u32| -> Vec<u32> {
            let mirror = unsafe { FwMem::rd(&l.core, 0x10000 + 0x40 * code + 4) };
            let reg = 0x20000 + 0x20 * code + 8;
            let mut v = vec![mirror];
            v.extend((1..4).map(|i| unsafe { FwMem::rd(&l.core, reg + 4 * i + 4) }));
            v
        };
        assert_eq!(
            record(first),
            [0, 0, 0x7f00, def_raw],
            "BIAS mirror, raw range, default"
        );
        assert_eq!(record(first + 7), [7, 0, 0x7f00, 0x7f00], "MIX starts wet");
        let (range, def) = l
            .driver
            .with_instance(|fx| (fx.knobs().range(0, 0), fx.knobs().default_raw(0, 0)));
        assert_eq!(range.0, (-64.0f32).to_bits(), "float minimum of BIAS");
        assert_eq!(range.1, 127.0f32.to_bits(), "float span of BIAS");
        assert_eq!(def, def_raw as i32);
        l.unload(0);
    }
}

/// The kit hooks seed a kit that holds no values of an effect from `DKRT_FXP_DEFS`, and match the stored effect ids with `DKRT_FXP_IDS`; both tables follow the chain order of
/// the rows, so after a reorder (the module that loaded second is now first) the ids and the defaults of the rows are swapped together. Host successor of the `swap` restart
/// of the `fx-kit-persist` device test.
#[test]
fn the_defaults_table_holds_the_defaults_of_each_row_in_chain_order_and_follows_a_reorder() {
    let _g = locked();
    let f = fixture(any_dsp_device());
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let ids = || -> Vec<i32> {
        let at = addr_of!(image::DKRT_FXP_IDS) as u32;
        (0..3).map(|i| unsafe { l.core.rd16(at + 2 * i) }).collect()
    };
    let defs = || -> Vec<i32> {
        let at = addr_of!(image::DKRT_FXP_DEFS) as u32;
        (0..24)
            .map(|i| unsafe { l.core.rd16(at + 2 * i) })
            .collect()
    };
    // module A: GAIN 0.5 (0x3200), MIX default 127 (0x7f00); module B: GAIN 0.25 (0x1900), MIX 64 (0x4000); the other words hold no knob
    let row = |gain, mix| [gain, 0, 0, 0, 0, 0, 0, mix];
    let a = row(0x3200, 0x7f00);
    let b = row(0x1900, 0x4000);
    let table = |first: [i32; 8], second: [i32; 8]| {
        let mut t = first.to_vec();
        t.extend(second);
        t.extend([0; 8]);
        t
    };
    let near = |got: Vec<i32>, want: Vec<i32>| {
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert!((g - w).abs() <= 1, "word {i}: {g:#x} against {w:#x}");
        }
    };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    assert_eq!(
        ids(),
        [ID_A as i32, ID_B as i32, 0],
        "A then B, no third row"
    );
    near(defs(), table(a, b));
    l.unload(1);
    l.unload(0);
    assert_eq!(ids(), [0, 0, 0]);
    assert_eq!(l.load(0, &f.b), dkrt_sdk::OK);
    assert_eq!(l.load(1, &f.a), dkrt_sdk::OK);
    assert_eq!(ids(), [ID_B as i32, ID_A as i32, 0], "B then A");
    near(defs(), table(b, a));
    l.unload(1);
    l.unload(0);
}

/// `n` effects that may run on the send bus and default to it, one page each.
fn send_effects_of(i: &mut Init, n: u32) {
    unsafe {
        for n in 0..n {
            let fx = build::add_fx(i.core, i.ctx(), n, c(b"Send Gain\0"), c(b"SND\0"));
            build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
            let p = build::fx_add_page(i.core, fx, c(b"Send Gain\0"), c(b"SND\0"));
            build::page_add_fx_param(
                i.core,
                p,
                c(b"Gain\0"),
                c(b"GAIN\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
}

fn one_send_effect(i: &mut Init) {
    send_effects_of(i, 1);
}

fn two_send_effects(i: &mut Init) {
    send_effects_of(i, 2);
}

/// The effect rows a module's load leaves: the route word of row `k` is 1 for the effects that fit the send cells of the image (`facts`: 2) and the four amount words are 0
/// (the settings hold no amount). This is words 18 to 22 of an effect row (`FXW_ROUTE`, `FXW_AMT0`), as the DSP gets them.
#[test]
fn the_effects_of_a_load_get_route_1_and_zero_amounts() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let m = Module {
        dsp: Dsp {
            fxs: 2,
            salt: 1,
            ..Dsp::default()
        },
        ..module(3, keys_four, two_send_effects, 1)
    };
    assert_eq!(l.load(0, &m), dkrt_sdk::OK);
    let (route, amt) = l.driver.with_instance(|fx| {
        (
            [fx.dsp().route(0), fx.dsp().route(1)],
            [fx.dsp().amt(0), fx.dsp().amt(1)],
        )
    });
    assert_eq!(route, [1, 1], "the route word of the two effect rows");
    assert_eq!(amt, [[0; 4]; 2], "no send amount");
    assert_eq!(sends_used(&l), 2, "two send cells in use");
    // what the DSP is sent: the route word and the amount words of each row, in the words 18 to 22 of the row
    let wire = l.core.link.borrow().t.words();
    let sent = |at: u32| {
        wire.iter()
            .rev()
            .find(|w| w.0 == WIN_FX && w.1 == at)
            .map(|w| w.2)
    };
    for k in 0..2u32 {
        let row = FX_ROW_WORDS * (6 + k);
        assert_eq!(sent(row + FXW_ROUTE), Some(1), "route word of row {k}");
        for a in 0..4 {
            assert_eq!(sent(row + FXW_AMT0 + a), Some(0), "amount {a} of row {k}");
        }
    }
    l.unload(0);
}

/// A module whose send effects find fewer cells than they need is refused (`E_PLAN_FIT`, and one error log entry names the send slots), and the refusal leaves the service's state, the link and the rows as they were; with
/// room made, the same module loads.
#[test]
fn a_send_effect_without_a_free_cell_refuses_the_load_and_changes_nothing() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, n: u32, init: fn(&mut Init)| Module {
        dsp: Dsp {
            fxs: n,
            salt: 1,
            ..Dsp::default()
        },
        ..module(sel, keys_four, init, 1)
    };
    // two cells in the image: the first module fills them
    assert_eq!(l.load(0, &sends(3, 2, two_send_effects)), dkrt_sdk::OK);
    let (view, wire_before) = (state(&l.core), l.core.link.borrow().t.words().len());
    // a second module that wants a cell
    let third = Module {
        dsp: Dsp {
            fxs: 1,
            salt: 3,
            ..Dsp::default()
        },
        ..module(1, keys_b, one_send_effect, 3)
    };
    assert_eq!(l.load(1, &third), dkrt_sdk::E_PLAN_FIT);
    let said: Vec<_> = l
        .core
        .calls()
        .iter()
        .filter_map(|c| match c {
            dkrt_test_support::ServiceCall::Log { kind, args, .. }
                if *kind == dkrt_sdk::logk::MOD_LOG =>
            {
                Some(args[..4].to_vec())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [[0x6678_3a20, 0x6e6f_2073, 0x656e_6420, 0x736c_6f74]],
        "the refusal says `fx: no send slot`"
    );
    assert_eq!(state(&l.core), view, "cells, pages, owners and rows");
    assert_eq!(
        l.core.link.borrow().t.words().len(),
        wire_before,
        "nothing went to the DSP"
    );
    // room is made: the module loads, and its effect has the cell
    l.unload(0);
    assert_eq!(l.load(1, &third), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1);
    l.unload(1);
}

/// A module with two send effects of which the second finds no cell is refused whole: the first effect's cell, rows and page go back, so the state is the one before the load.
#[test]
fn a_module_whose_second_send_effect_is_refused_leaves_nothing_of_the_first() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, keys: fn() -> KeysCopy, n: u32, init: fn(&mut Init), salt| Module {
        dsp: Dsp {
            fxs: n,
            salt,
            ..Dsp::default()
        },
        ..module(sel, keys, init, salt)
    };
    // one of the two cells is taken
    assert_eq!(
        l.load(0, &sends(0, keys_a, 1, one_send_effect, 1)),
        dkrt_sdk::OK
    );
    let view = state(&l.core);
    // the first effect of this module takes the other cell, the second finds none
    assert_eq!(
        l.load(1, &sends(3, keys_four, 2, two_send_effects, 3)),
        dkrt_sdk::E_PLAN_FIT
    );
    assert_eq!(state(&l.core), view, "cells, pages, owners and rows");
    assert_eq!(sends_used(&l), 1);
    l.unload(0);
}

/// The knob table of the image (its rows start at code 40) and a check that the knob rows of effect rows 1 and 2 are free: each can be leased and given back. Effect row 0 is the
/// first module's. A knob row is `image::WORDS` (8) codes.
fn knob_rows_free(l: &Lifecycle<Provided<FxRecipe>>, what: &str) {
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 40)
        })
        .expect("the knob table");
    for code in 48..64 {
        assert_eq!(
            l.core.table_add_at(table, code, 9, code, &[0u8; 96]),
            0,
            "{what}: code {code}"
        );
        assert_eq!(l.core.table_release(table, code), 0);
    }
}

/// A refused load frees the knob rows of the module's first effect, which fx leaves to the loader: the runtime's undo runs the service's `remove` (`package.rs:443`, here
/// `driver.remove`), and the take-down vacates the module's rows (`take_down.rs:177`, here `tables().vacate`), before the module can load again. Also when the refused load replaces a
/// module that was unloaded.
#[test]
fn a_refused_second_effect_leaves_the_first_effects_knob_rows_free_before_a_new_load() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, keys: fn() -> KeysCopy, n: u32, init: fn(&mut Init), salt| Module {
        dsp: Dsp {
            fxs: n,
            salt,
            ..Dsp::default()
        },
        ..module(sel, keys, init, salt)
    };
    let two = sends(3, keys_four, 2, two_send_effects, 3);
    assert_eq!(
        l.load(0, &sends(0, keys_a, 1, one_send_effect, 1)),
        dkrt_sdk::OK
    );
    // one cell is free: the first effect takes it and its knob rows, the second finds none
    assert_eq!(l.load(1, &two), dkrt_sdk::E_PLAN_FIT);
    knob_rows_free(&l, "a refused load");
    // a replace: the module of record 1 goes, a larger one takes its place and is refused
    assert_eq!(
        l.load(1, &sends(1, keys_b, 1, one_send_effect, 5)),
        dkrt_sdk::OK
    );
    l.unload(1);
    assert_eq!(l.load(1, &two), dkrt_sdk::E_PLAN_FIT);
    knob_rows_free(&l, "a refused replace");
    // the cell is free again for the module that fits
    l.unload(0);
    assert_eq!(l.load(1, &two), dkrt_sdk::OK);
    l.unload(1);
}

/// A table that refuses the row of a send cell refuses the load with the table's own status, and gives the cell back: the next load, with the row free, takes it.
#[test]
fn a_refused_send_row_refuses_the_load_and_gives_the_cell_back() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let one = Module {
        dsp: Dsp {
            fxs: 1,
            salt: 1,
            ..Dsp::default()
        },
        ..module(0, keys_a, one_send_effect, 1)
    };
    // the first send row (code 90, `send_block` of the image) is leased to a consumer that is not the module
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 90)
        })
        .expect("the send table");
    // a row of the table: the two columns, 96 bytes
    let held = l.core.table_add_at(table, 90, 2, 90, &[0u8; 96]);
    assert_eq!(held, 0, "the test's lease");
    let view = state(&l.core);
    assert_eq!(l.load(0, &one), dkrt_sdk::E_BUSY);
    assert_eq!((state(&l.core), sends_used(&l)), (view, 0));
    assert_eq!(l.core.table_release(table, 90), 0);
    assert_eq!(l.load(0, &one), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1);
    l.unload(0);
}

const KIT_CELL: u32 = 0x7000;
const KIT_A: u32 = 0x4000_1000;
const KIT_B: u32 = 0x4000_3000;

/// The live kit in the image: the cell `KIT_CELL` is the kit pointer cell of the effect pages, and word `j` of effect row `k` lives at array index `8k + j`.
fn with_kit(core: &mut FakeCore) {
    unsafe {
        assert_eq!(
            image::PageTable.bind_facts(core, &facts(KIT_CELL, 2, 13), [0, 0]),
            dkrt_sdk::OK
        )
    };
}

/// `image` with a live kit.
fn image_with_kit(core: &mut FakeCore) {
    image(core);
    with_kit(core);
}

/// A live kit: the first effect word's index, the kit array, and the mark the pages put in it.
fn kit_array(kit: u32) -> u32 {
    kit + 0x14
}

/// The hooks of the contract's case 13: the knob of effect row 0 in the live kit (`KIT_CELL` holds kit `KIT_A` or `KIT_B`), and the firmware's kit-load count.
fn parked_knobs() -> ParkedKnobs {
    ParkedKnobs {
        image: with_kit,
        kit: |core, n| unsafe { core.wr(KIT_CELL, if n == 0 { KIT_A } else { KIT_B }) },
        get: |core| unsafe { core.rd16(kit_array(core.rd(KIT_CELL))) },
        set: |core, v| unsafe { core.wr16(kit_array(core.rd(KIT_CELL)), v) },
        kit_loaded: |_| unsafe {
            let n = core::ptr::addr_of_mut!(image::DKRT_FXP_NLOAD);
            core::ptr::write_volatile(n, core::ptr::read_volatile(n) + 1);
        },
        kit_reset: || unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(image::DKRT_FXP_NLOAD), 0)
        },
    }
}

/// An effect with a send route that is reloaded gets its send cell back with the module (the unload gives the cell and the page row back, the load takes them again).
/// Docs: docs/plans/extension-model.md, E5b.
#[test]
fn a_reloaded_effect_gets_its_send_cell_and_page_row_back() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the effect with the default route "send": a send cell
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1, "the effect has its send cell");
    l.core.live_op.set(1);
    assert_eq!(
        l.driver.with_instance(
            |fx| <Fx as dkrt_abi::provider::Provider<FakeCore>>::can_stop(fx, &l.core)
        ),
        Ok(()),
        "an effect with a send route is torn down"
    );
    l.unload(0);
    assert_eq!(sends_used(&l), 0, "the cell is given back with the module");
    assert_eq!(page_owner(&l, 0), 0);
    l.core.live_op.set(0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1, "the route comes back");
    assert_eq!(page_owner(&l, 0), 1);
    l.unload(0);
}

/// The parked values are stamped for each row with the module's name, the effect id and the kit (the contract's case 13 covers the module and kit parts): the removal
/// of another module's effect later does not refresh the stamp of a row that was parked before a kit was loaded.
#[test]
fn the_removal_of_another_effect_does_not_refresh_the_stamp_of_a_parked_row() {
    let _g = locked();
    let mut f = fixture(DT2.id);
    f.image = image_with_kit;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let k = parked_knobs();
    (k.kit)(&l.core, 0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    let default = (k.get)(&l.core);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    (k.set)(&l.core, 0x1234);
    l.unload(0);
    (k.kit_loaded)(&l.core);
    l.unload(1);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!((k.get)(&l.core), default, "a kit was loaded after the row was parked: the removal of another effect does not refresh its stamp");
    l.unload(0);
    (k.kit_reset)();
}

/// An effect enters the glyphs of its knobs in the table of the effect pages when it loads and takes every code of its page back when it unloads (which is what unloading the fx service
/// does to each of its effects), so no entry points into the image of an effect that left.
#[test]
fn an_effect_unload_takes_its_glyphs_out_of_the_table() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(glyph_code(), None, "no glyph before the effect loads");
    let glyphed = module(0, keys_a, glyph_fx, 1);
    assert_eq!(l.load(0, &glyphed), dkrt_sdk::OK);
    let (_, glyph) = glyph_code().expect("the knob has its glyph");
    assert_eq!(glyph, 0x7000);
    l.unload(0);
    assert_eq!(glyph_code(), None, "the unload cleared the knob's code");
}

/// `image_with_kit` for a device whose kit object holds the 16 Sound objects: track `t` of the kit starts at `SOUND_OFF + t * SOUND_STRIDE`, its array at 0x14 into the object,
/// and send cell `c` is the halfword `SEND_INDEX[c]` of that array.
const SOUND_OFF: u32 = 0x400;
const SOUND_STRIDE: u32 = 0x100;
const SEND_INDEX: [u32; 2] = [5, 6];

fn image_with_sounds(core: &mut FakeCore) {
    image(core);
    let facts = DeviceFacts {
        sound_off: SOUND_OFF,
        sound_stride: SOUND_STRIDE,
        send_index: SEND_INDEX,
        ..facts(KIT_CELL, 2, 13)
    };
    unsafe {
        assert_eq!(
            image::PageTable.bind_facts(core, &facts, [0, 0]),
            dkrt_sdk::OK
        )
    };
}

/// The halfword of the send knob of cell `cell` in track `track` of `kit`.
fn send_at(kit: u32, cell: usize, track: u32) -> u32 {
    kit + SOUND_OFF + SOUND_STRIDE * track + 0x14 + 2 * SEND_INDEX[cell]
}

/// The service's tables, zero as at the start, when a test of the kit begins and ends: the kit last seen is state of the tables, and a test that follows must not meet it.
struct FreshTables;

impl FreshTables {
    fn new() -> FreshTables {
        Self::zero();
        FreshTables
    }
    fn zero() {
        // SAFETY: the test holds the lock of the suite
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(image::DKRT_FXP_NLOAD), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!(image::DKRT_FXP_NINIT), 0);
        }
        dkrt_svc_fx::route_view::RouteView.reset();
    }
}

impl Drop for FreshTables {
    fn drop(&mut self) {
        Self::zero();
    }
}

/// The module record + 1 that has a loaded effect (a page) in row `k` (0: none); the block the device tests read says the same.
fn page_owner(l: &Lifecycle<'_, Provided<FxRecipe>>, k: usize) -> u8 {
    let held = l
        .driver
        .with_instance(|fx| fx.effects().effect(k).map_or(0, |e| e.module().byte()));
    // SAFETY: the test holds the lock of the suite
    let published = unsafe { (*addr_of!(image::DKRT_FX_COUNTS)).page_owner[k] };
    assert_eq!(
        published, held,
        "the owner of the page, as the device tests read it"
    );
    held
}

/// The send cells in use.
fn sends_used(l: &Lifecycle<'_, Provided<FxRecipe>>) -> u32 {
    l.driver.with_instance(|fx| fx.sends().used())
}

/// One pass of the UI loop.
fn pass(l: &Lifecycle<'_, Provided<FxRecipe>>) {
    l.driver.with_instance(|fx| {
        <Fx as dkrt_abi::provider::Ticker<FakeCore>>::tick(
            fx,
            &l.core,
            dkrt_abi::service::tick_phase::LATE,
        )
    });
}

/// The amount a track's send knob shows, and the settings entry that keeps the amounts of the effect (16 bytes, one for each track).
fn stored_amounts(core: &FakeCore) -> Option<Vec<u8>> {
    core.settings
        .borrow()
        .iter()
        .find(|(k, _)| k.starts_with(b"fx/send/"))
        .map(|(_, v)| v.clone())
}

/// A turn of the send knob of a track is an amount for that track: it is kept in the settings, one byte for each track.
#[test]
fn a_send_amount_turned_on_a_track_is_kept_in_the_settings() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    // the first pass sees the kit and writes the stored amounts (none) into it
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    let mut want = vec![0u8; 16];
    want[3] = 40;
    assert_eq!(stored_amounts(&l.core), Some(want));
    l.unload(0);
}

/// After a reload the stored amounts are read back and the first pass writes them into the sound objects, which the firmware zeroed.
#[test]
fn the_send_amounts_of_a_track_come_back_into_the_kit_after_a_reload() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    l.unload(0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 0) };
    pass(&l);
    assert_eq!(unsafe { l.core.rd16(send_at(KIT_A, 0, 3)) }, 40 << 8);
    l.unload(0);
}

/// A pattern's kit is another object: the stored amounts are written into it before anything is read from it, so its zeroes are not taken as turns.
#[test]
fn the_send_amounts_are_written_into_a_kit_object_the_firmware_switches_to() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    unsafe { l.core.wr(KIT_CELL, KIT_B) };
    pass(&l);
    assert_eq!(unsafe { l.core.rd16(send_at(KIT_B, 0, 3)) }, 40 << 8);
    let mut want = vec![0u8; 16];
    want[3] = 40;
    assert_eq!(stored_amounts(&l.core), Some(want), "the switch is no turn");
    l.unload(0);
}

/// A table that refuses a knob's row after the first knob of the effect was written refuses the load, and the first knob's row is not left leased: the rows, pages, cells and
/// owners are as before, and the same module loads once the row is free.
#[test]
fn a_refused_knob_row_refuses_the_load_and_leaves_no_knob_row_leased() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the knob rows of the image start at code 40: knob 0 is code 40, MIX (word 7) is code 47; the MIX row is leased to a consumer that is not the module
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 40)
        })
        .expect("the knob table");
    assert_eq!(l.core.table_add_at(table, 47, 2, 47, &[0u8; 96]), 0);
    let view = state(&l.core);
    assert_ne!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(state(&l.core), view);
    assert_eq!(
        l.core.table_add_at(table, 40, 2, 40, &[0u8; 96]),
        0,
        "knob 0's row is free again"
    );
    assert_eq!(l.core.table_release(table, 40), 0);
    assert_eq!(l.core.table_release(table, 47), 0);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    l.unload(0);
}

/// The words of the table of the effect pages that name where a write lands (the word map of `image/words.rs`: they are what the hooks read).
const T_ROWS: usize = 3;
const T_ROW_SIZE: usize = 4;
const T_PAGES: usize = 6;
const T_LIST: usize = 7;
const T_COUNT: usize = 9;
const T_IDS: usize = 28;

/// What the service did since `from` calls of the core, as the places it wrote to, in order and each place once in a row: the list of the FX view (`list`), a page row (`page`), the
/// effect IDs and the defaults the kit hooks read (`ids`, `defs`), a row of a table (`row` when it is given back), the link's live values (`forget`), a row of the send page
/// (`send`) and the words of the DSP row (`dsp`: a write to the link's window by the chain, not the service's own).
fn trace(_core: &FakeCore, from: usize) -> Vec<&'static str> {
    use dkrt_test_support::ServiceCall::*;
    let inf = addr_of!(image::DKRT_FXP_TAB) as *const u32;
    let w = |i: usize| unsafe { core::ptr::read_volatile(inf.add(i)) };
    let rows = w(T_ROWS)..w(T_ROWS) + w(T_PAGES) * w(T_ROW_SIZE);
    let list = w(T_LIST)..w(T_LIST) + 4 * 32;
    let mut out: Vec<&'static str> = Vec::new();
    for call in _core.calls().iter().skip(from) {
        let at = match call {
            Wr(a, _) if rows.contains(a) => "page",
            Wr(a, _) if list.contains(a) || *a == w(T_COUNT) => "list",
            Wr(..) => "send",
            Wr16(a, _) if (w(T_IDS)..w(T_IDS) + 64).contains(a) => "ids",
            Wr16(..) => "defs",
            TableRelease { .. } => "row",
            LinkForget { .. } => "forget",
            _ => continue,
        };
        if out.last() != Some(&at) {
            out.push(at);
        }
    }
    out
}

/// A one-effect module with a send effect: its load takes a knob row and a send cell.
fn one_send(sel: u32, keys: fn() -> KeysCopy) -> Module {
    Module {
        dsp: Dsp {
            fxs: 1,
            salt: 1,
            ..Dsp::default()
        },
        ..module(sel, keys, one_send_effect, 1)
    }
}

/// The order of the writes of a load, an unload and a refused load (`Fx::load_effect`, `Fx::unload_module`, `forget_row`). What a hook, the DSP or the firmware's lists read goes in the
/// order of the code before the parts were split. A load publishes the kit hooks' defaults and ID, the page row and the list. An unload takes the pages out of the list first, then
/// for each row: the page row, the kit hooks' ID and defaults (the parameter rows stay: the loader frees them at vacate, `PlatformTable::vacate_consumer`), the send cell (its row, then the count of the send page), the link's live values of the row (the first `forget` is the loader's clear of the
/// DSP row, which runs before `detach`). A refusal gives back what it took through the same calls, and the refusal of the knob rows, which took nothing else, only gives the rows back.
#[test]
fn a_load_an_unload_and_a_refusal_write_in_one_order() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let at = || l.core.calls().len();
    // a load, and the unload of the module
    let n = at();
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(trace(&l.core, n), ["defs", "ids", "page", "list"]);
    let n = at();
    l.unload(0);
    let undo = ["list", "page", "ids", "defs", "forget"];
    assert_eq!(trace(&l.core, n), [&["forget"], &undo[..]].concat());
    // a send effect adds the send cell between the rows and the link
    let n = at();
    assert_eq!(l.load(0, &one_send(0, keys_a)), dkrt_sdk::OK);
    let sent = trace(&l.core, n);
    assert_eq!(&sent[sent.len() - 2..], ["page", "list"], "{sent:?}");
    let n = at();
    l.unload(0);
    assert_eq!(
        trace(&l.core, n),
        ["forget", "list", "page", "ids", "defs", "send", "row", "list", "forget"]
    );
    // a knob row refused: the rows that were written go back, nothing else was taken
    let table = |first: u32| {
        (0..8u32)
            .find(|h| {
                l.core
                    .as_service(|| l.core.table_info(*h))
                    .is_ok_and(|i| i.first as u32 == first)
            })
            .expect("a table")
    };
    let knobs = table(40);
    assert_eq!(l.core.table_add_at(knobs, 47, 2, 47, &[0u8; 96]), 0);
    let n = at();
    assert_ne!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(trace(&l.core, n), ["row"]);
    assert_eq!(l.core.table_release(knobs, 47), 0);
    // a send row refused: the page row, the kit hooks' words and the link go back, as in an unload and in its order, then the knob rows
    let sends = table(90);
    assert_eq!(l.core.table_add_at(sends, 90, 2, 90, &[0u8; 96]), 0);
    let n = at();
    assert_eq!(l.load(0, &one_send(0, keys_a)), dkrt_sdk::E_BUSY);
    assert_eq!(trace(&l.core, n), ["page", "ids", "defs", "forget", "row"]);
    assert_eq!(l.core.table_release(sends, 90), 0);
}

/// One effect that allows `allowed` and defaults to `def`.
fn routed_effect(i: &mut Init, allowed: u32, def: u32) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Route Gain\0"), c(b"RTE\0"));
        build::fx_routes(i.core, fx, allowed, def);
        let p = build::fx_add_page(i.core, fx, c(b"Route Gain\0"), c(b"RTE\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
    }
}

fn both_default_master(i: &mut Init) {
    routed_effect(i, ROUTE_MASTER | ROUTE_SEND, ROUTE_MASTER);
}

fn both_default_send(i: &mut Init) {
    routed_effect(i, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
}

fn master_only(i: &mut Init) {
    routed_effect(i, ROUTE_MASTER, ROUTE_MASTER);
}

fn send_only(i: &mut Init) {
    routed_effect(i, ROUTE_SEND, ROUTE_SEND);
}

/// The route an effect gets and the status of its load, for each effect (what it allows and its default), saved route (none, master, send, a byte that is no route), whether the send
/// cells are free or all taken by other effects, and whether the device has a send page. This is the one rule of the route pick; the answers are the ones the code had before the planner
/// decided it, but for the one agreed change: an effect that only works on a send does not load on a device with no send page (it ran on the master there).
#[test]
fn the_route_an_effect_gets_is_the_planners_answer_on_every_device() {
    use dkrt_sdk::{E_PLAN_FIT, OK};
    const M: i32 = 0;
    const S: i32 = 1;
    let effects: [(&str, fn(&mut Init)); 4] = [
        ("both, default master", both_default_master),
        ("both, default send", both_default_send),
        ("master only", master_only),
        ("send only", send_only),
    ];
    let saved: [(&str, Option<u8>); 4] = [
        ("none", None),
        ("master", Some(0)),
        ("send", Some(1)),
        ("junk", Some(7)),
    ];
    // (the load, the route word) of `effects` x `saved`, with free cells, with every cell taken, with a send page of 0 cells and with no send page
    let free: [[(i32, i32); 4]; 4] = [
        [(OK, M), (OK, M), (OK, S), (OK, M)],
        [(OK, S), (OK, M), (OK, S), (OK, S)],
        [(OK, M), (OK, M), (OK, M), (OK, M)],
        [(OK, S), (OK, S), (OK, S), (OK, S)],
    ];
    let taken: [[(i32, i32); 4]; 4] = [
        [(OK, M), (OK, M), (E_PLAN_FIT, 0), (OK, M)],
        [(E_PLAN_FIT, 0), (OK, M), (E_PLAN_FIT, 0), (E_PLAN_FIT, 0)],
        [(OK, M), (OK, M), (OK, M), (OK, M)],
        [(E_PLAN_FIT, 0); 4],
    ];
    // a page with no cells is full: the answers of `taken`, as the code before the planner (`fxsend/apply.rs`: `want` and no cell to claim is `E_PLAN_FIT`)
    let zero = taken;
    let none: [[(i32, i32); 4]; 4] = [
        [(OK, M), (OK, M), (OK, M), (OK, M)],
        [(OK, M), (OK, M), (OK, M), (OK, M)],
        [(OK, M), (OK, M), (OK, M), (OK, M)],
        [(E_PLAN_FIT, 0); 4],
    ];
    for p in ALL.iter().filter(|p| p.dyn_types > 0) {
        for (kind, table) in [
            ("free", &free),
            ("taken", &taken),
            ("zero", &zero),
            ("none", &none),
        ] {
            let f = fixture_with(
                p.id,
                match kind {
                    "none" => image_no_send,
                    "zero" => image_no_cells,
                    _ => image,
                },
            );
            for (e, (en, init)) in effects.iter().enumerate() {
                for (s, (sn, setting)) in saved.iter().enumerate() {
                    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
                    let at = if kind == "taken" {
                        assert_eq!(
                            l.load(
                                0,
                                &Module {
                                    dsp: Dsp {
                                        fxs: 2,
                                        salt: 1,
                                        ..Dsp::default()
                                    },
                                    ..module(3, keys_four, two_send_effects, 1)
                                }
                            ),
                            OK
                        );
                        1
                    } else {
                        0
                    };
                    if let Some(v) = setting {
                        l.core
                            .settings
                            .borrow_mut()
                            .push((b"fx/route/fake".to_vec(), vec![*v]));
                    }
                    let subject = Module {
                        dsp: Dsp {
                            fxs: 1,
                            salt: 5,
                            ..Dsp::default()
                        },
                        ..module(1, keys_b, *init, 5)
                    };
                    let got = l.load(at, &subject);
                    let route = if got == OK {
                        l.driver.with_instance(|fx| {
                            let k = fx
                                .effects()
                                .iter()
                                .filter(|(_, r)| matches!(r, Row::Loaded(_)))
                                .map(|(k, _)| k)
                                .last()
                                .unwrap();
                            fx.dsp().route(k) as i32
                        })
                    } else {
                        0
                    };
                    assert_eq!(
                        (got, route),
                        table[e][s],
                        "device {} {kind}: {en}, saved {sn}",
                        p.id
                    );
                }
            }
        }
    }
}
