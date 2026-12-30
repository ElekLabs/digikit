//! A project load moves effects to the routes it saved: two effects that swap the only send cell, over the service's load and unload, a fake of the project service and of the
//! live job. The amounts and knob values after the moves are the loaded project's.
mod fixture;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_svc_fx::image;
use dkrt_svc_fx::project_part::{BEFORE_FREEZE, INSTALLED};
use dkrt_test_support::contract::{locked, Fixture, Module};
use dkrt_test_support::{FakeCore, ServiceCall};
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::project::*;
use fixture::*;

/// The image with one send cell and the project's kits.
fn one_cell(core: &mut FakeCore) {
    image_with_cells(core, 1, 13);
    with_kit(core);
    unsafe {
        // `with_kit` binds two cells
        assert_eq!(
            image::PageTable.bind_facts(core, &facts(KIT_CELL, 1, 13)),
            dkrt_sdk::OK
        );
        core.wr(PROJECT_CELL, PROJECT);
        core.wr(PROJECT + 0x10, DATA);
        core.wr(KIT_CELL, DATA + KIT_BASE);
    }
}

fn one_cell_fixture() -> &'static Fixture {
    let mut f = fixture(DT2.id);
    f.image = one_cell;
    Box::leak(Box::new(f))
}

/// The two effects, both allowed on both routes and default send: `a` in record 0, `b` in record 1.
fn effect_module(rec: usize) -> Module {
    if rec == 0 {
        module(0, keys_a, fx_alt, 2)
    } else {
        module(1, keys_b, dyn_fx_gain_b_send, 3)
    }
}

const IDS: [&str; 2] = ["test/a", "test/b"];
const ON_MASTER: u8 = 0;
const ON_SEND: u8 = 1;

fn send_at(kit: u32) -> u32 {
    DATA + KIT_BASE + kit * STRIDE + SOUND_OFF + 0x14 + 2 * SEND_INDEX[0]
}

fn amount(r: &Run, kit: u32) -> i32 {
    unsafe { r.l.core.rd16(send_at(kit)) >> 8 }
}

fn turn(r: &Run, kit: u32, to: i32) {
    unsafe { r.l.core.wr16(send_at(kit), to << 8) }
}

/// The open project has these routes for the two effects.
fn project_routes(r: &Run, routes: [u8; 2]) {
    *r.l.core.project.borrow_mut() = Some(
        IDS.iter()
            .zip(routes)
            .map(|(id, route)| (format!("~fx/route/{id}").into_bytes(), vec![route]))
            .collect(),
    );
}

/// Both effects loaded, `a` on the master and `b` on the send bus.
fn two_loaded(f: &'static Fixture) -> Run {
    let r = run(f);
    for (rec, id) in IDS.iter().enumerate() {
        let mut loaded = r.l.core.loaded.borrow_mut();
        if loaded.len() <= rec {
            loaded.resize(rec + 1, (vec![0], vec![0]));
        }
        loaded[rec] = (
            format!("{id}\0").into_bytes(),
            format!("modules/{id}.dkm\0").into_bytes(),
        );
    }
    project_routes(&r, [ON_MASTER, ON_SEND]);
    pass(&r.l);
    for rec in 0..2 {
        assert_eq!(r.l.load(rec, &effect_module(rec)), dkrt_sdk::OK);
    }
    pass(&r.l);
    r
}

fn queued(r: &Run) -> Vec<String> {
    r.l.core
        .live_calls
        .borrow()
        .iter()
        .map(|(_, path)| String::from_utf8_lossy(path).into_owned())
        .collect()
}

/// The reload job of record `rec`, as the runtime runs it: the module goes, comes again and the job ends with the load's status.
fn job(r: &Run, rec: usize) -> i32 {
    r.l.unload(rec);
    let status = r.l.load(rec, &effect_module(rec));
    r.l.core.live_job.set([2, status as u32, 0, 0, 0]);
    pass(&r.l);
    status
}

fn sends_of(r: &Run) -> [bool; 2] {
    r.l.driver
        .with_instance(|fx| core::array::from_fn(|k| fx.effects().is_send(k)))
}

/// Project B puts `a` on the only send cell and `b` on the master: `b` leaves first, `a` follows, and the kits hold B's send amounts and knob values.
#[test]
fn a_project_that_swaps_two_effects_moves_the_leaving_one_first_with_its_values() {
    let _g = locked();
    let r = two_loaded(one_cell_fixture());
    // project B: `a` sends 70 in kit 2 and turns its knob, `b` is on the master and turns its knob
    let b_project = {
        project_routes(&r, [ON_SEND, ON_MASTER]);
        r.tell(INSTALLED);
        assert_eq!(
            queued(&r),
            ["modules/test/b.dkm"],
            "the leaving effect first"
        );
        assert_eq!(job(&r, 1), dkrt_sdk::OK);
        assert_eq!(queued(&r).len(), 2);
        assert_eq!(job(&r, 0), dkrt_sdk::OK);
        assert_eq!(sends_of(&r), [true, false]);
        turn(&r, 2, 70);
        set_word(&r.l.core, 2, 0, 0, 0x1100);
        set_word(&r.l.core, 2, 1, 0, 0x2200);
        r.tell(BEFORE_FREEZE);
        r.project.bytes_now()
    };
    // project A again: the other way round, with its own values
    r.project.set(&[]);
    project_routes(&r, [ON_MASTER, ON_SEND]);
    r.tell(INSTALLED);
    assert_eq!(job(&r, 0), dkrt_sdk::OK);
    assert_eq!(job(&r, 1), dkrt_sdk::OK);
    assert_eq!(sends_of(&r), [false, true]);
    turn(&r, 2, 30);
    set_word(&r.l.core, 2, 0, 0, 0x3300);
    // back to B
    r.project.set(&b_project);
    project_routes(&r, [ON_SEND, ON_MASTER]);
    r.tell(INSTALLED);
    assert_eq!(job(&r, 1), dkrt_sdk::OK);
    assert_eq!(job(&r, 0), dkrt_sdk::OK);
    assert_eq!(sends_of(&r), [true, false]);
    assert_eq!(amount(&r, 2), 70);
    assert_eq!(word(&r.l.core, 2, 0, 0), 0x1100);
    assert_eq!(word(&r.l.core, 2, 1, 0), 0x2200);
    assert!(
        !r.l.core
            .calls()
            .iter()
            .any(|c| matches!(c, ServiceCall::SettingsPut(..))),
        "a move writes no device setting"
    );
    pass(&r.l);
    assert_eq!(queued(&r).len(), 6, "nothing more to move");
    r.l.unload(0);
    r.l.unload(1);
}

/// A second project installed while the first move runs: the move ends, and the next one is decided by the second project.
#[test]
fn a_project_loaded_during_a_move_decides_anew() {
    let _g = locked();
    let r = two_loaded(one_cell_fixture());
    project_routes(&r, [ON_SEND, ON_MASTER]);
    r.tell(INSTALLED);
    assert_eq!(queued(&r), ["modules/test/b.dkm"]);
    // the job runs: the second project wants the routes the effects had
    project_routes(&r, [ON_MASTER, ON_SEND]);
    r.tell(INSTALLED);
    assert_eq!(queued(&r).len(), 1, "one job at a time");
    assert_eq!(job(&r, 1), dkrt_sdk::OK);
    assert_eq!(
        sends_of(&r),
        [false, true],
        "the load read the second project"
    );
    pass(&r.l);
    assert_eq!(queued(&r).len(), 1, "nothing is left to move");
    r.l.unload(0);
    r.l.unload(1);
}

/// Both projects' effects want the only cell: the holder keeps it, and the other one's reload is refused as at a boot.
#[test]
fn an_effect_with_no_cell_to_get_is_refused_by_its_load() {
    let _g = locked();
    let r = two_loaded(one_cell_fixture());
    project_routes(&r, [ON_SEND, ON_SEND]);
    r.tell(INSTALLED);
    assert_eq!(queued(&r), ["modules/test/a.dkm"]);
    assert_eq!(job(&r, 0), dkrt_sdk::E_PLAN_FIT);
    assert_eq!(sends_used(&r.l), 1);
    pass(&r.l);
    assert_eq!(queued(&r).len(), 1);
    r.l.unload(1);
}

/// The effect that was refused for want of the cell is silent: its knob values and send amounts stay in the project through saves, and it has them again when it is loaded with a
/// free cell (the project service's restore does that).
#[test]
fn a_refused_effect_keeps_its_values_through_a_save_and_returns_with_them() {
    let _g = locked();
    let r = two_loaded(one_cell_fixture());
    // `a` on the send bus with an amount and a knob value of its own
    project_routes(&r, [ON_SEND, ON_MASTER]);
    r.tell(INSTALLED);
    assert_eq!(job(&r, 1), dkrt_sdk::OK);
    assert_eq!(job(&r, 0), dkrt_sdk::OK);
    turn(&r, 2, 70);
    set_word(&r.l.core, 2, 0, 0, 0x1100);
    r.tell(BEFORE_FREEZE);
    // `a` is gone while `b` takes the only cell: then `a` wants it too and is refused
    r.l.unload(0);
    project_routes(&r, [ON_SEND, ON_SEND]);
    r.tell(INSTALLED);
    assert_eq!(job(&r, 1), dkrt_sdk::OK, "`b` takes the free cell");
    assert_eq!(r.l.load(0, &effect_module(0)), dkrt_sdk::E_PLAN_FIT);
    pass(&r.l);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    r.l.unload(1);
    // another project in between, then the saved one: what `a` gets back comes from the saved part
    r.project.set(&[]);
    r.tell(INSTALLED);
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(r.l.load(0, &effect_module(0)), dkrt_sdk::OK);
    pass(&r.l);
    assert_eq!(amount(&r, 2), 70);
    assert_eq!(word(&r.l.core, 2, 0, 0), 0x1100);
    r.l.unload(0);
}
