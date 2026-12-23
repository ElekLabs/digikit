//! Draw and overlay: what the content is given and how the result is composited.
use crate::native_page::fake_firmware::*;
use crate::native_page::*;
use dkrt_test_support::FakeCore;

#[test]
fn draw_hands_content_the_state_and_refuses_bad_tracks() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let mut v = FakeView::new().set(40, 112 << 8);
    let (mut clip, mut fw, mut m, mut cl) = (
        Clip::default(),
        Firmware::default(),
        Module::default(),
        Clipped::empty(),
    );
    assert_eq!(
        draw(&t, &v, &mut clip, &mut fw, &mut cl, &mut m),
        Draw::Handled
    );
    assert_eq!(m.states.len(), 1);
    v.track = 16;
    assert_eq!(
        draw(&t, &v, &mut clip, &mut fw, &mut cl, &mut m),
        Draw::Stock
    );
    assert_eq!(m.states.len(), 1);
    v.track = 0;
    v.ty = 4; // another machine type: stock
    assert_eq!(
        draw(&t, &v, &mut clip, &mut fw, &mut cl, &mut m),
        Draw::Stock
    );
}

#[test]
fn draw_composites_the_clipped_bitmap_and_page_dots() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let v = FakeView::new();
    let (mut clip, mut fw, mut m, mut cl) = (
        Clip::default(),
        Firmware::default(),
        Module::default(),
        Clipped::empty(),
    );
    draw(&t, &v, &mut clip, &mut fw, &mut cl, &mut m);
    assert_eq!(fw.fills[0], [25, 0, 127, 52, 0]);
    let (x, w, plane1) = &fw.blits[0];
    assert_eq!((*x, *w), (25, 99));
    assert_eq!(plane1[0], u32::MAX);
    assert_eq!(plane1[1], u32::MAX << 11);
    assert_eq!(
        &fw.fills[1..],
        // FakeView is on page 1 of 2: finding 188's page-1 dots (pixel at y 30, current 3x3 at y 22..24)
        &[[126, 30, 126, 30, 1], [125, 22, 127, 24, 1]]
    );
}

#[test]
fn wide_canvas_moves_the_origin_left() {
    let core = FakeCore::new();
    let t = table(&core, FLAG_WIDE_CANVAS, 1);
    let (mut clip, mut fw, mut m, mut cl) = (
        Clip::default(),
        Firmware::default(),
        Module::default(),
        Clipped::empty(),
    );
    draw(&t, &FakeView::new(), &mut clip, &mut fw, &mut cl, &mut m);
    assert_eq!((fw.blits[0].0, fw.blits[0].1), (17, 107));
}

#[test]
fn overlay_page_draws_in_two_steps_and_masks_only_filled_rectangles() {
    let core = FakeCore::new();
    let t = table(&core, FLAG_STOCK_OVERLAY, 0);
    let mut v = FakeView::new();
    v.index = 0;
    let (mut clip, mut fw, mut m, mut cl) = (
        Clip::default(),
        Firmware::default(),
        Module::default(),
        Clipped::empty(),
    );
    m.rects = std::vec![[0, 0, 22, 19, 1]];
    assert_eq!(
        draw(&t, &v, &mut clip, &mut fw, &mut cl, &mut m),
        Draw::StockThenOverlay
    );
    assert!(m.states.is_empty() && fw.blits.is_empty());
    overlay(&t, &v, &mut clip, &mut fw, &mut cl, &mut m);
    assert_eq!(m.states.len(), 1);
    assert!(
        fw.fills.is_empty(),
        "an overlay clears nothing and draws no dots"
    );
    let plane1 = &fw.blits[0].2;
    // x = 0, rows y 0..=19 are the bottom-origin rows 33..=52: band 1, bits 30..=11
    assert_eq!(plane1[0], 0);
    assert_eq!(plane1[1], 0x7fff_f800);
    assert_eq!(plane1[2 * 23], 0);
    // revalidation: the view changed under the stock draw
    v.ty = 9;
    let before = m.states.len();
    overlay(&t, &v, &mut clip, &mut fw, &mut cl, &mut m);
    assert_eq!(m.states.len(), before);
}
