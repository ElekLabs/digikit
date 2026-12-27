//! The rows the effects of a module take (`RowWants`) and the event the commit logs for `module:check`.
mod claimed;
mod declared;
use claimed::claim_row;
use declared::Module;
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

/// One effect of `knobs` knobs, with the routes `routes` when given.
fn module(knobs: usize, routes: Option<(u32, u32)>) -> Module {
    let mut d = Module::new();
    let fx = d.effect("Echo", "ECH");
    if let Some((allowed, def)) = routes {
        d.routes(fx, allowed, def);
    }
    for _ in 0..knobs {
        d.knob(fx, "Time", "TIME", DK_PERCENT, [0.0, 1.27, 0.5]);
    }
    d
}

fn effect(knobs: usize, routes: Option<(u32, u32)>) -> Box<OpenCollection> {
    let module = module(knobs, routes);
    let core = FakeCore::new();
    let mut b = Box::new(OpenCollection::new());
    let size = CollectionSize {
        fxs: 1,
        params: CollectionSize::slots().params,
    };
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe { b.begin(0, &size, load_scratch(size.bytes())) };
    core.declared.borrow_mut().insert(1, module.0.clone());
    b.collection_mut()
        .declare(&core, 1, module.0.counts())
        .expect("collected");
    b
}

#[test]
fn an_effect_takes_a_row_for_each_knob_and_one_for_mix_and_a_send_row_when_it_may_run_on_a_send_bus(
) {
    let w = RowWants::of(effect(3, Some((ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND))).collection());
    assert_eq!((w.param_rows(), w.send_rows()), (4, 1));
    let w = RowWants::of(effect(1, Some((ROUTE_SEND, ROUTE_SEND))).collection());
    assert_eq!((w.param_rows(), w.send_rows()), (2, 1));
}

#[test]
fn an_effect_on_the_master_only_takes_no_send_row() {
    let w = RowWants::of(effect(2, Some((ROUTE_MASTER, ROUTE_MASTER))).collection());
    assert_eq!((w.param_rows(), w.send_rows()), (3, 0));
    // with no route declared the effect runs on the master only
    let w = RowWants::of(effect(2, None).collection());
    assert_eq!((w.param_rows(), w.send_rows()), (3, 0));
}

#[test]
fn a_collection_with_no_effect_takes_nothing() {
    let b = OpenCollection::new();
    assert!(RowWants::of(b.collection()).is_none());
}

#[test]
fn the_declare_pass_logs_the_rows_for_module_check() {
    let _rows = locked();
    let mut core = FakeCore::new();
    core.set_dynfx(6, 4);
    let mut fx = Fx::new();
    claim_row(&mut fx, &core, 0, 1);
    let module = module(2, Some((ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND)));
    let mut k = KeysCopy::empty();
    k.add_key(SERVICE_EFFECT, KIND_EFFECT, 0x1234).unwrap();
    let bytes = Records::scratch_bytes(&fx, &core, &k);
    Records::begin(&mut fx, &core, 0, &k, load_scratch(bytes));
    core.declared.borrow_mut().insert(1, module.0.clone());
    let mut sink = RecordSink::measure();
    let mut declare = |fx: &mut Fx, phase| {
        let mut ctx = ModuleCommitCtx::new(phase, 0, 0x4000, &k, &mut sink);
        ctx.declared = module.0.counts();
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
