//! Old against new (docs/design/parameter-table.md section 5): the same effect declared by builder calls and by entries, loaded on the Digitakt II and the Digitone II, leaves
//! the same record section, the same parameter and page rows, the same words for the DSP, the same glyphs and the same rows counted. Deleted with the builder calls.
mod declared_effect;
mod fixture;
use declared_effect::*;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_sdk::logk;
use dkrt_svc_fx::knobs::glyph_entry;
use dkrt_test_support::contract::{locked, Fixture, Init, Lifecycle};
use dkrt_test_support::{FakeCore, Provided, ServiceCall};
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;

const PARAM_TABLE: u32 = 0x10000;
const ROW_BYTES: u32 = 0x3c;
/// The stock rows the effect knobs copy (`[fx] template_*`).
const TEMPLATES: [u32; 3] = [0x75, 0x73, 0x79];

/// `[rows] recipe` of the two device files that have effects: how each of the 15 words of a row is made.
const RECIPE_DT2: [u32; 15] = [
    0x00, 0x105, 0x100, 0x101, 0x102, 0x14, 0x106, 0x107, 0x20, 0x24, 0x103, 0x2c, 0x104, 0x34,
    0x38,
];
const RECIPE_DN2: [u32; 15] = [
    0x00, 0x108, 0x100, 0x101, 0x102, 0x14, 0x18, 0x1c, 0x20, 0x24, 0x103, 0x2c, 0x104, 0x34, 0x38,
];

/// The test image with a whole row recipe and stock template rows whose words all differ, so that every word of a new row shows where it came from.
fn image_with_recipe(core: &mut FakeCore, recipe: &[u32; 15]) {
    let mut rows = rows_info();
    rows[dkrt_svc_rows::rows_info::w::PF_SIZE] = ROW_BYTES;
    rows[dkrt_svc_rows::rows_info::w::SPEC..][..15].copy_from_slice(recipe);
    let mut facts = facts(0, 2, 13);
    [
        facts.template_percent,
        facts.template_bipolar,
        facts.template_mix,
    ] = TEMPLATES;
    image_of(core, rows, &facts);
    for t in TEMPLATES {
        for i in 0..ROW_BYTES / 4 {
            unsafe {
                core.wr(
                    PARAM_TABLE + t * ROW_BYTES + 4 * i,
                    0x5000_0000 | t << 8 | i,
                )
            };
        }
    }
}

fn image_dt2(core: &mut FakeCore) {
    image_with_recipe(core, &RECIPE_DT2);
}
fn image_dn2(core: &mut FakeCore) {
    image_with_recipe(core, &RECIPE_DN2);
}

/// What one load of the module leaves behind.
struct Loaded {
    section: Vec<u8>,
    memory: dkrt_test_support::contract::Snapshot,
    glyphs: Vec<String>,
    /// the parameter and send rows the service says the module takes
    counted: Vec<[u32; 5]>,
}

fn load(f: &Fixture, init: fn(&mut Init)) -> Loaded {
    let l = Lifecycle::<Provided<FxRecipe>>::new(f);
    let section = l.load_staged(0, &effect_module(init)).expect("the load");
    pass(&l);
    let glyphs = (0..64)
        .map(|code| format!("{:?}", glyph_entry(code)))
        .collect();
    let counted = l
        .core
        .calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, args, .. } if *kind == logk::MODULE_FX_ROWS => Some(*args),
            _ => None,
        })
        .collect();
    let memory = l.snapshot();
    l.unload(0);
    Loaded {
        section,
        memory,
        glyphs,
        counted,
    }
}

fn same(device: u32, image: fn(&mut FakeCore), calls: fn(&mut Init), table: fn(&mut Init)) {
    let _g = locked();
    let f = Box::leak(Box::new(fixture_with(device, image)));
    let (old, new) = (load(f, calls), load(f, table));
    assert!(old.section == new.section, "the record sections differ");
    assert_eq!(old.memory.diff(&new.memory), "", "rows or DSP words differ");
    assert_eq!(old.glyphs, new.glyphs);
    assert_eq!(old.counted, new.counted);
    assert_eq!(old.counted.len(), 1, "the effect was counted");
}

#[test]
fn ascend_gives_the_same_words_from_its_entries_as_from_its_calls() {
    same(DT2.id, image_dt2, ascend_calls, ascend_entries);
    same(DN2.id, image_dn2, ascend_calls, ascend_entries);
}

#[test]
fn freqshift_gives_the_same_words_from_its_entries_as_from_its_calls() {
    same(DT2.id, image_dt2, fshift_calls, fshift_entries);
    same(DN2.id, image_dn2, fshift_calls, fshift_entries);
}

#[test]
fn an_effect_that_declares_everything_gives_the_same_words_from_its_entries_as_from_its_calls() {
    same(DT2.id, image_dt2, all_calls, all_entries);
    same(DN2.id, image_dn2, all_calls, all_entries);
}
