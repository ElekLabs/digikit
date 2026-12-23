//! The route an effect gets and the status of its load, over what it allows, the saved route and the send cells.
mod fixture;
use dkrt_abi::profiles::ALL;
use dkrt_svc_fx::declared::{ROUTE_MASTER, ROUTE_SEND};
use dkrt_svc_fx::effects::Row;
use dkrt_test_support::contract::{Dsp, Init, Lifecycle, Module};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::*;

/// How a case sets its effect up.
type Setup = fn(&mut Init);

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
    let _g = dkrt_test_support::contract::locked();
    use dkrt_sdk::{E_PLAN_FIT, OK};
    const M: i32 = 0;
    const S: i32 = 1;
    let effects: [(&str, Setup); 4] = [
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
    // a page with no cells is full: the answers of `taken`, as the code before the planner (`Sends::lease`: `want` and no cell to claim is `E_PLAN_FIT`)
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
