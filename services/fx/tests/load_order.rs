//! The order of the writes of a load, an unload and a refused load.
mod fixture;
use core::ptr::addr_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_abi::provider::Provider;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image::{self};
use dkrt_svc_fx::view_pages::ViewFacts;
use dkrt_test_support::contract::{locked, Dsp, Lifecycle, Module};
use dkrt_test_support::{subject, FakeCore, Provided};
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::*;

/// The words of the table of the effect pages that name where a write lands (the word map of `image/bound_table_words.rs`: they are what the hooks read).
const T_ROWS: usize = 3;
const T_ROW_SIZE: usize = 4;
const T_PAGES: usize = 6;
const T_IDS: usize = 28;

/// Three fake effect views with room for every page, as the service leaves them: the main screen pointer at `MAIN`, each view's list at `VIEW + 0x100`.
const MAIN: u32 = 0x0100_0000;
const VPTR: u32 = 0x0100_0004;
const VIEW: u32 = 0x0100_1000;
const VIEW_STEP: u32 = 0x1000;

fn views(core: &FakeCore) {
    // SAFETY: the fake core's memory
    let wr = |a: u32, v: u32| unsafe { core.wr(a, v) };
    let screen = 0x0100_0200;
    wr(MAIN, screen);
    for (i, (field, stock)) in [(0x124u32, 1u32), (0x13c, 3), (0x144, 5)]
        .into_iter()
        .enumerate()
    {
        let view = VIEW + VIEW_STEP * i as u32;
        let list = view + 0x100;
        wr(screen + field, view);
        wr(view, VPTR);
        wr(view + 0x7c, list);
        wr(view + 0x80, list + 4 * stock);
        wr(view + 0x84, list + 32);
        for n in 0..stock {
            wr(list + 4 * n, 1 + n);
        }
    }
    subject::<Fx, _>(|fx| {
        fx.use_views(ViewFacts {
            main: MAIN,
            vptr: [VPTR; 3],
            view_at: [0x124, 0x13c, 0x144],
            begin_at: 0x7c,
            end_at: 0x80,
            cap_at: 0x84,
            index_at: 0x90,
        })
    });
}

/// What the service did since `from` calls of the core, as the places it wrote to, in order and each place once in a row: the page lists of the views (`list`), a page row (`page`), the
/// effect IDs and the defaults the kit hooks read (`ids`, `defs`), a row of a table (`row` when it is given back), the link's live values (`forget`), a row of the send page
/// (`send`) and the words of the DSP row (`dsp`: a write to the link's window by the chain, not the service's own).
fn trace(_core: &FakeCore, from: usize) -> Vec<&'static str> {
    use dkrt_test_support::ServiceCall::*;
    let inf = addr_of!(image::DKRT_FXP_TAB) as *const u32;
    let w = |i: usize| unsafe { core::ptr::read_volatile(inf.add(i)) };
    let rows = w(T_ROWS)..w(T_ROWS) + w(T_PAGES) * w(T_ROW_SIZE);
    let list = VIEW..VIEW + 3 * VIEW_STEP;
    // the ID array and no more: the defaults array follows it in the statics, and a wider window would take their writes for IDs
    let ids_len = core::mem::size_of_val(unsafe { &*addr_of!(image::DKRT_FXP_IDS) }) as u32;
    let mut out: Vec<&'static str> = Vec::new();
    for call in _core.calls().iter().skip(from) {
        let at = match call {
            Wr(a, _) if rows.contains(a) => "page",
            Wr(a, _) if list.contains(a) => "list",
            Wr(..) => "send",
            Wr16(a, _) if (w(T_IDS)..w(T_IDS) + ids_len).contains(a) => "ids",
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
/// order of the code before the parts were split. A load publishes the kit hooks' defaults and ID, the page row and the views' lists. An unload takes the pages out of the views first, then
/// for each row: the page row (the kit hooks keep the parked row's ID and defaults; the parameter rows stay: the loader frees them at vacate, `PlatformTable::vacate_consumer`), the link's live values of the row (the first `forget` is the loader's clear of the
/// DSP row, which runs before `detach`), then the send cell's row. A refusal of the knob rows or of the send cell only gives the knob rows back.
#[test]
fn a_load_an_unload_and_a_refusal_write_in_one_order() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    views(&l.core);
    let at = || l.core.calls().len();
    // a load, and the unload of the module
    let n = at();
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(trace(&l.core, n), ["defs", "ids", "page", "list"]);
    let n = at();
    l.unload(0);
    let undo = ["list", "page", "forget"];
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
        ["forget", "list", "page", "forget", "send", "row"]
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
    // a send row refused: only the knob rows go back; the page row, the kit hooks' words and the link of a row never loaded are not written
    let sends = table(90);
    assert_eq!(l.core.table_add_at(sends, 90, 2, 90, &[0u8; 96]), 0);
    let n = at();
    assert_eq!(l.load(0, &one_send(0, keys_a)), dkrt_sdk::E_BUSY);
    assert_eq!(trace(&l.core, n), ["row"]);
    assert_eq!(l.core.table_release(sends, 90), 0);
}

/// fx goes after its effect modules (the loader takes consumers down first), and its sites are back before `stop`: the views already list their stock pages then, so
/// no paint between those steps draws an effect page. The same holds for a start that failed before any effect was placed.
#[test]
fn no_view_is_written_at_the_stop_of_the_service_once_its_effects_are_gone() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    views(&l.core);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    l.unload(0);
    let n = l.core.calls().len();
    subject::<Fx, _>(|fx| l.core.as_service(|| Provider::stop(fx, &l.core)));
    assert!(!trace(&l.core, n).contains(&"list"));
}
