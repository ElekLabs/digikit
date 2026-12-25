//! The machine selection view caches the machine list (`machine_list/selection_view`): when the service builds it again.
mod fixture;

use dkrt_abi::provider::Provider;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::FakeCore;
pub use fixture::file::*;

/// The machine selection view caches the machine list: a reload rebuilds it through the info table `machine_view` of core/ui (word 0: the variable that holds the view, word 1: the
/// builder), once the module's rows are in the DSP (`on_loaded`), and a load outside a reload does not.
#[test]
fn the_machine_list_is_rebuilt_at_the_end_of_every_reload() {
    use std::cell::RefCell;
    use std::rc::Rc;
    const VAR: u32 = 0x7000_0000;
    const BUILD: u32 = 0x4006_0f50;
    let calls: Rc<RefCell<Vec<(u32, Vec<usize>)>>> = Rc::default();
    let table = |var: u32, build: u32| vec![var, build];
    let run = |words: Vec<u32>, view: u32, phase: u32| {
        let mut core = FakeCore::new();
        core.set_rows_info(vec![0u32; w::WORDS]);
        core.info_tables
            .push((dkheader::name_hash("machine_view"), words));
        core.mem.borrow_mut().insert(VAR, view);
        core.live_op.set(phase);
        let log = calls.clone();
        *core.on_call.borrow_mut() = Some(Box::new(move |a, args| {
            log.borrow_mut().push((a, args.to_vec()));
            0
        }));
        Provider::reload_done(&mut Machines::new(), &core);
        let got = calls.borrow().clone();
        calls.borrow_mut().clear();
        got
    };
    assert_eq!(
        run(table(VAR, BUILD), 0x1234_5678, 1),
        vec![(BUILD, vec![0x1234_5678])],
        "the builder gets the stored view"
    );
    assert_eq!(
        run(table(VAR, BUILD), 0x1234_5678, 0),
        vec![(BUILD, vec![0x1234_5678])],
        "after a reload that failed too"
    );
    assert!(
        run(table(VAR, BUILD), 0, 1).is_empty(),
        "the view does not exist yet"
    );
    assert!(
        run(table(0, 0), 0x1234_5678, 1).is_empty(),
        "an image without the hook has no view variable or builder"
    );
}

/// `stop` builds the cached machine list again after the loader restored the list patches and the rank hook: the view's builder gets the stored view; with no view (or an image
/// without the hook that remembers it) nothing is called.
#[test]
fn stop_builds_the_cached_machine_list_again() {
    use std::cell::RefCell;
    use std::rc::Rc;
    const VAR: u32 = 0x7000_0000;
    const BUILD: u32 = 0x4006_0f50;
    let run = |var: u32, build: u32, view: u32| {
        let calls: Rc<RefCell<Vec<(u32, Vec<usize>)>>> = Rc::default();
        let mut core = FakeCore::new();
        core.set_rows_info(vec![0u32; w::WORDS]);
        core.info_tables
            .push((dkheader::name_hash("machine_view"), vec![var, build]));
        core.mem.borrow_mut().insert(VAR, view);
        let log = calls.clone();
        *core.on_call.borrow_mut() = Some(Box::new(move |a, args| {
            log.borrow_mut().push((a, args.to_vec()));
            0
        }));
        Provider::stop(&mut Machines::new(), &core);
        let got = calls.borrow().clone();
        got
    };
    assert_eq!(
        run(VAR, BUILD, 0x1234_5678),
        vec![(BUILD, vec![0x1234_5678])]
    );
    assert!(run(VAR, BUILD, 0).is_empty(), "the view does not exist yet");
    assert!(
        run(0, 0, 0x1234_5678).is_empty(),
        "no view variable or builder"
    );
}
