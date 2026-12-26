//! A page's callbacks over the fake core: run as its module, with and without `arg`, and not at all once the module is gone or another file is in its record.
use super::*;
use crate::native_page::fake_firmware::*;
use crate::native_page::{draw_page, turn_page, Clipped, Draw, Event, PageTable};
use dkrt_abi::module_callback::ModuleInstance;
use dkrt_test_support::FakeCore;
use std::{boxed::Box, vec::Vec};

const OWNER: u8 = 2;
const DRAW: u32 = 0x1000;
const INPUT: u32 = 0x2000;
const ARG: u32 = 0x3000;

/// A core with the module loaded and a table with its page: LOCAL control 9 on encoder A.
fn loaded(with_arg: bool) -> (FakeCore, Box<PageTable>) {
    let core = FakeCore::new();
    core.fake_module_code(DRAW..ARG + 4);
    core.load_module(OWNER, b"test/page\0");
    let mut t = Box::new(PageTable::new(0));
    core.place(&mut *t);
    let mut bindings = [[0u32; 3]; 8];
    bindings[0] = [2, 9, 0];
    let module = ModuleInstance::of(&core, OWNER);
    t.register(
        3,
        1,
        2,
        0,
        b"T",
        DRAW,
        INPUT,
        &bindings,
        &[],
        ARG,
        with_arg,
        module,
    )
    .unwrap();
    (core, t)
}

/// A draw and a turn of the page: what the draw hook answers, the blits that reached the firmware and what the turn hook answers.
fn used(core: &FakeCore, t: &PageTable) -> (Draw, usize, u32) {
    let v = FakeView::new();
    let (mut clip, mut fw, mut cl) = (Clip::default(), Firmware::default(), Clipped::empty());
    let mut content = ModuleContent::new(core);
    let page = t.page(3, 1).unwrap();
    let draw = draw_page(page, &v, &mut clip, &mut fw, &mut cl, &mut content);
    let event = Event {
        control: 1,
        delta: 1,
        coarse: false,
        func: false,
    };
    let turned = turn_page::<Clip>(page, &v, &event, &mut content);
    (draw, fw.blits.len(), turned)
}

/// (owner, function, word count, whether the first word is the arg) of each call.
fn calls(core: &FakeCore) -> Vec<(u8, u32, usize, bool)> {
    core.module_args_calls
        .borrow()
        .iter()
        .map(|(owner, f, args)| (*owner, *f as u32, args.len(), args[0] == ARG as usize))
        .collect()
}

#[test]
fn draw_and_input_run_as_the_page_module() {
    let (core, t) = loaded(true);
    assert_eq!(used(&core, &t), (Draw::Handled, 1, 1));
    assert_eq!(
        calls(&core),
        [(OWNER, DRAW, 3, true), (OWNER, INPUT, 3, true)]
    );
}

#[test]
fn a_page_without_arg_gets_two_words() {
    let (core, t) = loaded(false);
    used(&core, &t);
    assert_eq!(
        calls(&core),
        [(OWNER, DRAW, 2, false), (OWNER, INPUT, 2, false)]
    );
}

#[test]
fn a_page_whose_module_is_gone_leaves_the_draw_and_the_turn_to_stock() {
    let (core, t) = loaded(true);
    core.unload_module(OWNER);
    assert_eq!(used(&core, &t), (Draw::Stock, 0, 0));
    // another file in the record: the generation moved, so the old page still runs nothing
    core.load_module(OWNER, b"test/other\0");
    assert_eq!(used(&core, &t), (Draw::Stock, 0, 0));
    assert!(calls(&core).is_empty());
}
