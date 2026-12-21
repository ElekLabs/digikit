//! The rows an effect module's builder calls take (`RowWants`) and the event the commit logs for `module:check`.
mod claimed;
use claimed::claim_row;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::Records;
use dkrt_abi::service::{commit_phase, ModuleCommitCtx, RecordSink};
use dkrt_sdk::*;
use dkrt_svc_fx::declared::*;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image::{KIND_EFFECT, SERVICE_EFFECT};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{load_scratch, FakeCore, ServiceCall};
use std::boxed::Box;

const DK_PERCENT: u32 = 1;

fn c(s: &'static [u8]) -> *const u8 {
    assert_eq!(s.last(), Some(&0));
    s.as_ptr()
}

/// One effect of `knobs` knobs on a page, with the routes `routes` when given (`dk_fx_set_routes`).
fn effect(knobs: usize, routes: Option<(u32, u32)>) -> Box<Builder> {
    let core = FakeCore::new();
    core.running.set(1);
    core.source.set(1);
    let mut b = Box::new(Builder::new());
    let size = CollectionSize::slots();
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe { b.begin(0, &size, load_scratch(size.bytes())) };
    unsafe {
        let fx = b.add_fx(&core, 4 as *mut u8, 0, c(b"Echo\0"), c(b"ECH\0"));
        if let Some((allowed, def)) = routes {
            b.fx_routes(&core, fx, allowed, def);
        }
        let pg = b.fx_add_page(&core, fx, c(b"Echo\0"), c(b"ECH\0"));
        for _ in 0..knobs {
            b.page_add_fx_param(
                &core,
                pg,
                c(b"Time\0"),
                c(b"TIME\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
    b
}

#[test]
fn an_effect_takes_a_row_for_each_knob_and_one_for_mix_and_a_send_row_when_it_may_run_on_a_send_bus(
) {
    let w = RowWants::of(effect(3, Some((ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND))).build());
    assert_eq!((w.param_rows(), w.send_rows()), (4, 1));
    let w = RowWants::of(effect(1, Some((ROUTE_SEND, ROUTE_SEND))).build());
    assert_eq!((w.param_rows(), w.send_rows()), (2, 1));
}

#[test]
fn an_effect_on_the_master_only_takes_no_send_row() {
    let w = RowWants::of(effect(2, Some((ROUTE_MASTER, ROUTE_MASTER))).build());
    assert_eq!((w.param_rows(), w.send_rows()), (3, 0));
    // without `dk_fx_set_routes` the effect runs on the master only
    let w = RowWants::of(effect(2, None).build());
    assert_eq!((w.param_rows(), w.send_rows()), (3, 0));
}

#[test]
fn a_collection_with_no_effect_takes_nothing() {
    let b = Builder::new();
    assert!(RowWants::of(b.build()).is_none());
}

#[test]
fn the_declare_pass_logs_the_rows_for_module_check() {
    let _rows = locked();
    dkrt_svc_fx::route_view::reset_published();
    let mut core = FakeCore::new();
    core.set_dynfx(6, 4);
    let mut fx = Fx::new();
    claim_row(&mut fx, &core, 0, 1);
    unsafe {
        let mut k = KeysCopy::empty();
        k.add_key(SERVICE_EFFECT, KIND_EFFECT, 0x1234).unwrap();
        let bytes = Records::scratch_bytes(&fx, &core, &k);
        Records::begin(&mut fx, &core, 0, &k, load_scratch(bytes));
        core.running.set(1);
        core.source.set(1);
        let b = fx.builder();
        let f = b.add_fx(&core, 4 as *mut u8, 0, c(b"Echo\0"), c(b"ECH\0"));
        b.fx_routes(&core, f, ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND);
        let p = b.fx_add_page(&core, f, c(b"Echo\0"), c(b"ECH\0"));
        for _ in 0..2 {
            b.page_add_fx_param(
                &core,
                p,
                c(b"Time\0"),
                c(b"TIME\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
    let mut k = KeysCopy::empty();
    k.add_key(SERVICE_EFFECT, KIND_EFFECT, 0x1234).unwrap();
    let mut sink = RecordSink::measure();
    let mut declare = |fx: &mut Fx, phase| {
        let ctx = ModuleCommitCtx {
            phase,
            base: 0,
            image_size: 0x4000,
            keys: &k,
            sink: &mut sink,
        };
        Records::commit(fx, &core, 0, &ctx)
    };
    assert_eq!(declare(&mut fx, commit_phase::PREPARE), Ok(()));
    let logged = |core: &FakeCore| -> Vec<[u32; 5]> {
        core.calls()
            .iter()
            .filter_map(|c| match c {
                ServiceCall::Log { kind, args, .. } if *kind == logk::MODULE_FX_ROWS => Some(*args),
                _ => None,
            })
            .collect()
    };
    // nothing is logged before the declare pass: a refused module declares no rows
    assert!(logged(&core).is_empty());
    assert_eq!(declare(&mut fx, commit_phase::DECLARE), Ok(()));
    let boot = core.boot_index.get();
    assert_eq!(logged(&core), std::vec![[boot, 3, 1, 0, 0]]);
}
