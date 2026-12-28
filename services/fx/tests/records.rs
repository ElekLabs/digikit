//! Host tests of the `fx` service over `FakeCore`: the handlers that need no firmware page (record refusal, the row words in publishing order, the clear
//! sequence). The page rows, the send cells and the kit tables are written through `FwMem`: `tests/contract.rs` loads and unloads whole effects and compares them
//! (the contract suite); the device tests (`core/fx`) cover the firmware's own use of them.
mod claimed;
use claimed::{claim_row, claim_row_with, claim_rows, pc_of, publish_row, EffectRecord};
use dkrt_abi::dsp::{FXW_ENABLED, FXW_P0, FXW_PC, FX_FREE_PC, FX_ROW_WORDS, MIX_ONE, WIN_FX};
use dkrt_abi::provider::{Consumer, ConsumerId, DspPart, Provider, Records, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{E_FORMAT, E_NO_REGISTRY, OK};
use dkrt_svc_fx::effects::{ModuleOwner, Row};
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image;
use dkrt_test_support::contract::locked;
use dkrt_test_support::{FakeCore, ServiceCall};
use std::sync::MutexGuard;

// A `FakeCore` has no `rows_info` table (`info_tables` is empty): an image without effect pages.

const REC: usize = 3;
const FIRST_ROW: u32 = 6;

/// A core whose `dynfx_info` says the effect table starts at row `FIRST_ROW`, with effect row 1 claimed by module record `REC` and published, and an owner that
/// has not bound a table (no `rows_info` here).
fn core_with_row() -> (MutexGuard<'static, ()>, FakeCore, Fx) {
    let rows_lock = locked();
    let mut core = FakeCore::new();
    core.set_dynfx(FIRST_ROW, 4);
    let mut fx = Fx::new();
    claim_row(&mut fx, &core, REC, 1);
    publish_row(&mut fx, &core, REC, 0);
    (rows_lock, core, fx)
}

/// An image without effect pages refuses an effect record before it writes anything, and its tick does nothing: the fx service runs over a fake core.
#[test]
fn without_effect_pages_a_record_is_refused_and_the_tick_is_silent() {
    let (_rows, core, mut fx) = core_with_row();
    let rec = [0u8; image::LEN_EFFECT as usize];
    let consumer = Consumer::new(ConsumerId::new(REC as u8 + 1), &[]);
    assert_eq!(
        Records::apply(&mut fx, &core, image::KIND_EFFECT, &rec, &consumer),
        Err(E_NO_REGISTRY)
    );
    assert_eq!(
        Records::apply(&mut fx, &core, 999, &rec, &consumer),
        Ok(()),
        "a kind of another service is not its business"
    );
    assert_eq!(
        Records::apply(&mut fx, &core, image::KIND_EFFECT, &rec[..8], &consumer),
        Err(E_FORMAT),
        "a body shorter than a record is refused before it is read"
    );
    Ticker::tick(&mut fx, &core, tick_phase::LATE);
    Provider::detach(&mut fx, &core, ConsumerId::new(REC as u8 + 1));
    assert!(
        core.calls().is_empty(),
        "no parameter row, no link write: {:?}",
        core.calls()
    );
}

/// A claimed effect row takes its flags and words from the DSP section's record, and the loader reads its words in the row's publishing order.
#[test]
fn a_claimed_effect_publishes_its_words_in_order() {
    let _rows = locked();
    let mut core = FakeCore::new();
    core.set_dynfx(FIRST_ROW, 4);
    let mut fx = Fx::new();
    let par = [10, 11, 12, 13, 14, 15, 16, 17];
    claim_row_with(
        &mut fx,
        &core,
        REC,
        1,
        EffectRecord {
            process: 0x10,
            par,
            flags: 2,
        },
    );
    {
        // effect ordinal 0 of the module is the claimed row 1; ordinal 1 does not exist
        assert_eq!((fx.dsp().flags(1), fx.dsp().par(1)), (2, par));
        let at = FX_ROW_WORDS * (FIRST_ROW + 1);
        let mut step = |n: u32| {
            let mut want = n;
            DspPart::row_step(&mut fx, &core, REC, &mut want, true)
                .map(|w| (w.win, w.word, w.value))
        };
        assert_eq!(step(0), Some((WIN_FX, at + FXW_P0, 10)));
        assert_eq!(step(7), Some((WIN_FX, at + FXW_P0 + 7, 17)));
        assert_eq!(step(11), Some((WIN_FX, at + FXW_ENABLED, 1)));
        assert_eq!(
            step(17),
            Some((WIN_FX, at + FXW_PC, pc_of(0x10))),
            "the pc goes last: it makes the row visible"
        );
        assert!(step(18).is_none(), "the row has 18 steps");
        assert_eq!(
            DspPart::attribute(
                &mut fx,
                &core,
                dkrt_sdk::fault::SITE_FX_MASTER,
                // the byte offset of the row in the effect table, as the DSP reports it
                4 * FX_ROW_WORDS * (FIRST_ROW + 1)
            ),
            Some(REC)
        );
    }
}

/// Clearing the rows of a module sends one sequence for the row (the pc to "free" first), drops its live values and frees the row.
#[test]
fn clearing_a_module_sends_the_free_pc_first_and_frees_the_row() {
    let (_rows, core, mut fx) = core_with_row();
    assert!(DspPart::clear(&mut fx, &core, REC));
    let at = FX_ROW_WORDS * (FIRST_ROW + 1);
    let wire = core.link.borrow().t.words();
    assert_eq!(
        wire.first().map(|w| (w.0, w.1, w.2)),
        Some((WIN_FX, at + FXW_PC, FX_FREE_PC))
    );
    assert!(wire
        .iter()
        .any(|w| w.1 == at + dkrt_abi::dsp::FXW_MIX && w.2 == MIX_ONE));
    assert!(!fx.dsp().published(1));
    // nothing published any more: a second clear sends nothing
    let n = wire.len();
    assert!(DspPart::clear(&mut fx, &core, REC));
    assert_eq!(core.link.borrow().t.words().len(), n);
    DspPart::release(&mut fx, &core, REC);
    assert!(!fx
        .effects()
        .of_module(ModuleOwner::of_record(REC).unwrap())
        .contains(1));
    assert_eq!(*fx.effects().row(1), Row::Free);

    assert!(!core
        .calls()
        .iter()
        .any(|c| matches!(c, ServiceCall::Log { .. })));
}

/// An effect is never what holds up a reload or an unload: the service refuses nothing, published row or not.
#[test]
fn a_published_effect_row_never_refuses_a_teardown() {
    let (_rows, core, mut fx) = core_with_row();
    // the owner keeps the default `can_stop`: it holds up nothing, whoever goes down
    let ask = |fx: &Fx| Provider::can_stop(fx, &core);
    assert_eq!(ask(&fx), Ok(()), "a published row");
    assert!(DspPart::clear(&mut fx, &core, REC));
    assert_eq!(ask(&fx), Ok(()), "a row claimed and not published");
}

#[test]
fn it_does_not_leave_with_its_last_effect_since_it_holds_the_values_of_the_kits() {
    let (_rows, core, fx) = core_with_row();
    assert!(!Provider::can_leave(&fx, &core));
}

/// The rows the module being reloaded owns count as free in the check of its new file (the teardown that precedes the load frees them), and the rows of another module
/// do not: with all four rows taken, a file of four effects fits the reload of their owner and no other load.
#[test]
fn the_rows_of_the_module_being_reloaded_count_as_free_in_the_row_check() {
    use dkrt_abi::dsp::DspSec;
    let (_rows, mut core, mut fx) = core_with_row();
    core.set_dynfx(FIRST_ROW, 4);
    // all four rows are taken: three by `REC`, the fourth by another module
    claim_rows(&mut fx, &core, REC, 2);
    claim_rows(&mut fx, &core, REC + 1, 1);
    let sec = |nfx: u32| DspSec {
        s: core::ptr::null(),
        version: 5,
        size: 0,
        image_size: 0,
        image_off: 0,
        reloc_off: 0,
        nreloc: 0,
        import_off: 0,
        nimport: 0,
        voice_off: 0,
        nvoice: 0,
        fx_off: 0,
        nfx,
        vstride: 0,
        bank_off: 0,
    };
    let mut run = |nfx: u32, live_op: u32| {
        core.live_op.set(live_op);
        let r = DspPart::check_rows(&mut fx, &core, &sec(nfx));
        core.live_op.set(0);
        r
    };
    let owner = REC as u32 + 1;
    assert_eq!(run(1, 0), Err(dkrt_sdk::E_DSP_ROWS), "no free row");
    assert_eq!(run(3, 0), Err(dkrt_sdk::E_DSP_ROWS), "no reload runs");
    assert_eq!(run(3, owner), Ok(()), "the module's own three rows");
    assert_eq!(
        run(4, owner),
        Err(dkrt_sdk::E_DSP_ROWS),
        "the fourth row is another module's"
    );
    assert_eq!(
        run(3, owner + 1),
        Err(dkrt_sdk::E_DSP_ROWS),
        "one row of the reloaded module is not enough"
    );
}

// ---- Records::check -------------------------------------------------------------------------------------------------------------------

/// A `register` section of `n` effect records of zero bodies, as the registry walker hands it to `check`.
fn section(n: usize) -> Vec<u8> {
    let mut s = vec![0u8; 16];
    s[12..16].copy_from_slice(&(n as u32).to_be_bytes());
    for _ in 0..n {
        let mut rec = vec![0u8; image::LEN_EFFECT as usize];
        rec[0..4].copy_from_slice(&dkrt_sdk::records::SERVICE_EFFECT.to_be_bytes());
        rec[4..8].copy_from_slice(&((image::KIND_EFFECT << 16) | image::LEN_EFFECT).to_be_bytes());
        s.extend(rec);
    }
    s
}

fn run_check(fx: &mut Fx, core: &FakeCore, step: u32, reg: &[u8]) -> Result<(), i32> {
    let c = dkrt_abi::service::CheckCtx {
        reg: reg.as_ptr(),
        image_size: 0x4000,
    };
    Records::check(fx, core, step, &c)
}

/// The count step refuses more effect records than the chain has rows, and accepts as many as it has; a step the service does not know accepts.
#[test]
fn the_count_step_refuses_more_effects_than_the_chain_takes() {
    use dkrt_abi::service::check_step;
    let (_rows, core, mut fx) = core_with_row();
    let max = dkrt_abi::dsp::MAX_FX;
    assert_eq!(
        run_check(&mut fx, &core, check_step::COUNTS, &section(max)),
        Ok(())
    );
    assert_eq!(
        run_check(&mut fx, &core, check_step::COUNTS, &section(max + 1)),
        Err(E_FORMAT)
    );
    assert_eq!(
        run_check(&mut fx, &core, check_step::ROWS, &section(max + 1)),
        Ok(())
    );
}

/// The effects step needs the effect pages of the image (`E_NO_REGISTRY` without them, also for a section with records only), and then the rule of each record; a section
/// without effect records needs neither.
#[test]
fn the_effects_step_needs_the_pages_and_the_rule_of_each_record() {
    use dkrt_abi::service::check_step;
    let _lock = dkrt_test_support::contract::locked();
    unsafe { image::PageTable.unbind() };
    let mut fx = Fx::new();
    let core = FakeCore::new();
    assert_eq!(
        run_check(&mut fx, &core, check_step::EFFECTS, &section(0)),
        Ok(())
    );
    assert_eq!(
        run_check(&mut fx, &core, check_step::EFFECTS, &section(1)),
        Err(E_NO_REGISTRY)
    );
    // with the effect pages of the image (the blocks of `rows_info` for a device that has them), a record of zero bytes breaks the rule (no name, no knob rows)
    let mut with = FakeCore::new();
    with.device = dkrt_svc_fx::image::all_device_facts()[0].device;
    with.set_rows_blocks(&[(2, 40, 24, 0x75), (3, 90, 2, 0x75)]);
    with.place_param_blocks(dkrt_svc_rows::param_blocks);
    assert_eq!(unsafe { image::PageTable.bind(&with) }, OK);
    assert_eq!(
        run_check(&mut fx, &with, check_step::EFFECTS, &section(1)),
        Err(E_FORMAT)
    );
    unsafe { image::PageTable.unbind() };
}
