use super::*;

const FRAMES: u32 = 48_000;
const WIDTH: u32 = 95;

fn frame(word: u32) -> u32 {
    SampleViewport::frame_of_word(FRAMES, word)
}

/// A viewport that was entered on the whole sample with START at word 0 and END at the full word.
fn entered() -> SampleViewport {
    let mut vp = SampleViewport::new();
    vp.enter(FRAMES, WIDTH, 0, FRAMES);
    vp
}

fn zoomed(steps: i32) -> SampleViewport {
    let mut vp = entered();
    vp.zoom(steps);
    vp
}

/// The column of frame `at` in the plot (the drawing's rule: `(at - first) * (width - 1) / span`).
fn column(r: ViewportReading, at: u32) -> u32 {
    (at - r.window.first) * (r.window.columns - 1) / r.window.span
}

#[test]
fn a_new_viewport_shows_the_whole_sample_with_start_active() {
    let r = entered().reading();
    assert_eq!(
        (r.window.first, r.window.span, r.end_active, r.ratio_q8),
        (0, FRAMES, 0, 256)
    );
    // a viewport of all zeros has seen nothing: it reads as one frame with no columns
    let r = SampleViewport::new().reading();
    assert_eq!(
        (r.window.first, r.window.span, r.word_per_column),
        (0, 0, 1)
    );
}

#[test]
fn a_zoom_step_is_the_eighth_root_of_two() {
    // 8 steps double it, 24 steps are x8
    assert_eq!(zoomed(8).reading().window.span, FRAMES / 2);
    assert_eq!(zoomed(24).reading().window.span, 6000);
    assert_eq!(zoomed(24).reading().ratio_q8, 2048);
    // one step: 256 / 279 of the sample
    assert_eq!(zoomed(1).reading().window.span, FRAMES * 256 / 279);
}

#[test]
fn zoom_stops_at_one_frame_per_column_and_at_the_whole_sample() {
    let mut vp = zoomed(1000);
    assert_eq!(vp.reading().window.span, WIDTH);
    let last = vp.reading();
    vp.zoom(1);
    assert_eq!(vp.reading(), last);
    // the turns past the end are not stored: one turn back leaves the last step
    vp.zoom(-1);
    assert!(vp.reading().window.span > WIDTH);
    vp.zoom(-1000);
    assert_eq!(vp.reading().window.span, FRAMES);
    // a sample shorter than the plot cannot zoom
    let mut short = SampleViewport::new();
    short.enter(60, WIDTH, 0, 60);
    short.zoom(40);
    assert_eq!(short.reading().window.span, 60);
    // zoom before any call does nothing
    let mut none = SampleViewport::new();
    none.zoom(5);
    assert_eq!(none, SampleViewport::new());
}

#[test]
fn zoom_keeps_the_active_marker_where_it_is_on_the_plot() {
    let mut vp = zoomed(24);
    // START at frame 20000, view [first, first + 6000]
    vp.sync(FRAMES, WIDTH, 20_000, FRAMES);
    let before = vp.reading();
    let at = column(before, 20_000);
    vp.zoom(8);
    let after = vp.reading();
    assert_eq!(after.window.span, 3000);
    assert!(column(after, 20_000).abs_diff(at) <= 1);
    vp.zoom(-8);
    let back = vp.reading();
    assert!(column(back, 20_000).abs_diff(at) <= 1);
}

#[test]
fn zoom_brings_a_marker_outside_the_view_to_the_centre() {
    let mut vp = zoomed(24);
    vp.sync(FRAMES, WIDTH, 20_000, FRAMES);
    // END is active and far outside; START is the one a zoom would keep: turn END last, then move the view away from it
    vp.sync(FRAMES, WIDTH, 20_000, 30_000);
    let r = vp.reading();
    assert!(r.window.first <= 30_000 && 30_000 - r.window.first <= r.window.span);
    // a view that does not hold the active marker (the zoom is turned with START active, the view scrolled by END earlier)
    let mut vp = zoomed(24);
    vp.sync(FRAMES, WIDTH, 0, 40_000);
    vp.sync(FRAMES, WIDTH, 0, 40_000);
    let mut again = vp;
    again.active = 0;
    again.zoom(8);
    let r = again.reading();
    assert_eq!(r.window.span, 3000);
    assert_eq!(r.window.first, 0);
}

#[test]
fn the_active_marker_is_start_on_entry_then_the_one_turned_last() {
    let mut vp = zoomed(24);
    assert_eq!(vp.reading().end_active, 0);
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, 47_000).end_active, 1);
    // nothing changed: it stays
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, 47_000).end_active, 1);
    assert_eq!(vp.sync(FRAMES, WIDTH, 100, 47_000).end_active, 0);
    // START wins when both changed in one draw
    assert_eq!(vp.sync(FRAMES, WIDTH, 200, 46_000).end_active, 0);
    // entering the page makes START active again
    vp.sync(FRAMES, WIDTH, 200, 46_000);
    assert_eq!(vp.sync(FRAMES, WIDTH, 200, 45_000).end_active, 1);
    vp.enter(FRAMES, WIDTH, 200, 45_000);
    assert_eq!(vp.reading().end_active, 0);
}

#[test]
fn the_view_follows_a_marker_that_leaves_it_and_keeps_it_at_the_edge() {
    let mut vp = zoomed(24); // span 6000, first 0
    vp.sync(FRAMES, WIDTH, 5_500, FRAMES);
    // START moves right out of [0, 6000]: the marker sits at the right edge, the view moved by the part past it
    let r = vp.sync(FRAMES, WIDTH, 6_400, FRAMES);
    assert_eq!((r.window.first, r.window.span), (400, 6000));
    assert_eq!(column(r, 6_400), WIDTH - 1);
    // a step further moves the view by that step
    let r = vp.sync(FRAMES, WIDTH, 6_410, FRAMES);
    assert_eq!(r.window.first, 410);
    // inside the view: no scroll, and a move back inside is not followed
    let r = vp.sync(FRAMES, WIDTH, 3_000, FRAMES);
    assert_eq!(r.window.first, 410);
    // left edge
    let r = vp.sync(FRAMES, WIDTH, 100, FRAMES);
    assert_eq!(r.window.first, 100);
    assert_eq!(column(r, 100), 0);
}

#[test]
fn a_move_larger_than_the_view_centres_the_marker() {
    let mut vp = zoomed(24);
    let r = vp.sync(FRAMES, WIDTH, 20_000, FRAMES);
    assert_eq!(r.window.first, 20_000 - 3_000);
    // END a little in from the end: it left the view by less than a view, so it sits at the right edge
    let r = vp.sync(FRAMES, WIDTH, 20_000, FRAMES - 100);
    assert_eq!(r.window.first, FRAMES - 100 - r.window.span);
    // END back to 30000, more than a view away: centred
    let r = vp.sync(FRAMES, WIDTH, 20_000, 30_000);
    assert_eq!(r.window.first, 30_000 - 3_000);
    // a jump to the start centres within the sample: first clamps at 0
    let r = vp.sync(FRAMES, WIDTH, 100, FRAMES - 100);
    assert_eq!(r.window.first, 0);
}

#[test]
fn the_view_stays_inside_the_sample() {
    let mut vp = zoomed(24);
    for end in [FRAMES, 47_999, 0, 1] {
        let r = vp.sync(FRAMES, WIDTH, 0, end);
        assert!(r.window.first + r.window.span <= FRAMES, "{r:?}");
    }
    for start in [FRAMES, 0, 24_000] {
        let r = vp.sync(FRAMES, WIDTH, start, 0);
        assert!(r.window.first + r.window.span <= FRAMES, "{r:?}");
    }
}

#[test]
fn a_new_sample_or_width_resets_to_the_whole_view() {
    let mut vp = zoomed(24);
    vp.sync(FRAMES, WIDTH, 20_000, FRAMES);
    let r = vp.sync(10_000, WIDTH, 0, 10_000);
    assert_eq!(
        (r.window.first, r.window.span, r.end_active),
        (0, 10_000, 0)
    );
    let mut vp = zoomed(24);
    let r = vp.sync(FRAMES, 64, 0, FRAMES);
    assert_eq!((r.window.first, r.window.span), (0, FRAMES));
}

#[test]
fn entering_brings_start_into_view() {
    // END was the marker last time: the view sits at the right end
    let mut vp = zoomed(24);
    vp.sync(FRAMES, WIDTH, 0, FRAMES - 10);
    assert_eq!(
        vp.reading().window.first,
        FRAMES - 10 - vp.reading().window.span
    );
    // START turned on another page, the page entered again: the view goes to START
    let start = frame(0x2400);
    vp.enter(FRAMES, WIDTH, start, FRAMES);
    let r = vp.reading();
    assert_eq!(r.end_active, 0);
    assert_eq!(r.window.first, start - r.window.span / 2);
    // START in view on entry: the view is left as it is
    vp.enter(FRAMES, WIDTH, start + 100, FRAMES);
    assert_eq!(vp.reading().window.first, r.window.first);
}

#[test]
fn start_36_end_127_at_x8_shows_the_active_marker_on_both_orders() {
    // 95 columns, x8, START at unit 36 (word 0x2400), END at unit 127 (word 0x7f00)
    let start = frame(36 << 8);
    let end = frame(127 << 8);
    assert_eq!((start, end), (13_606, FRAMES));
    // START turned last
    let mut vp = zoomed(24);
    let r = vp.sync(FRAMES, WIDTH, start, end);
    assert_eq!(r.window.span, 6000);
    assert!(
        start >= r.window.first && start - r.window.first <= r.window.span,
        "START in view: {r:?}"
    );
    assert_eq!(r.end_active, 0);
    // END turned last (from 126.9 to 127: here from START at 36 to END at the end)
    let mut vp = zoomed(24);
    vp.sync(FRAMES, WIDTH, start, end - 300);
    let r = vp.sync(FRAMES, WIDTH, start, end);
    assert_eq!(r.end_active, 1);
    assert!(end - r.window.first <= r.window.span, "END in view: {r:?}");
    assert_eq!(column(r, end), WIDTH - 1);
    // the page is left and entered again with START at 36: START is in view, not the stale END view
    vp.enter(FRAMES, WIDTH, start, end);
    let r = vp.reading();
    assert!(
        start >= r.window.first && start - r.window.first <= r.window.span,
        "START in view on entry: {r:?}"
    );
}

#[test]
fn a_sync_with_the_same_inputs_changes_nothing() {
    let mut vp = zoomed(24);
    let a = vp.sync(FRAMES, WIDTH, 30_000, FRAMES);
    let state = vp;
    let b = vp.sync(FRAMES, WIDTH, 30_000, FRAMES);
    assert_eq!((a, state), (b, vp));
    let mut c = vp;
    c.enter(FRAMES, WIDTH, 30_000, FRAMES);
    c.enter(FRAMES, WIDTH, 30_000, FRAMES);
    let mut d = vp;
    d.enter(FRAMES, WIDTH, 30_000, FRAMES);
    assert_eq!(c, d);
}

#[test]
fn a_column_is_worth_the_words_it_spans() {
    // whole sample: 0x7f00 / 95 columns
    assert_eq!(entered().reading().word_per_column, WORD_FULL / WIDTH);
    // x8: an eighth of it
    assert_eq!(zoomed(24).reading().word_per_column, WORD_FULL / 8 / WIDTH);
    // never 0
    assert_eq!(zoomed(1000).reading().word_per_column, 1);
}

#[test]
fn a_marker_is_the_frame_of_the_whole_word() {
    assert_eq!(frame(0), 0);
    assert_eq!(frame(WORD_FULL), FRAMES);
    // the low byte counts: 0x2400 and 0x24ff are not the same frame
    assert!(frame(0x24ff) > frame(0x2400));
    // a word above the full one stays at the end
    assert_eq!(frame(0xffff), FRAMES);
    // a long sample does not overflow
    assert_eq!(SampleViewport::frame_of_word(u32::MAX, WORD_FULL), u32::MAX);
}

#[test]
fn the_header_is_read_version_first_so_a_newer_layout_of_another_size_is_newer_not_uninitialised() {
    let mut vp = SampleViewport::new();
    assert_eq!(vp.check(), Ok(()));
    vp.version = STATE_VERSION + 1;
    vp.size = STATE_SIZE + 8;
    assert_eq!(vp.check(), Err(ViewportFault::NewerVersion));
    vp.size = STATE_SIZE - 4;
    assert_eq!(vp.check(), Err(ViewportFault::NewerVersion));
    vp.version = 0;
    assert_eq!(vp.check(), Err(ViewportFault::Uninitialised));
    vp.version = STATE_VERSION;
    vp.size = STATE_SIZE - 4;
    assert_eq!(
        vp.check(),
        Err(ViewportFault::Uninitialised),
        "too small for this layout"
    );
}

#[test]
fn the_proportion_is_exact_against_the_64_bit_product() {
    // the cases that matter: the whole word range over 2^25 frames, the zoom's offset, a plot wider than 256 columns
    let mut seed = 0x1234_5678u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    for _ in 0..20_000 {
        let d = (next() >> (next() % 24)).max(1);
        let value = if next() % 2 == 0 {
            next() % (d as u64 + 1) as u32
        } else {
            d
        };
        let n = next() >> (next() % 32);
        let want = (value as u64 * n as u64 / d as u64) as u32;
        if (value as u64 * n as u64 / d as u64) <= u32::MAX as u64 {
            assert_eq!(fraction(value, n, d), want, "{value} * {n} / {d}");
        }
    }
    assert_eq!(fraction(1 << 25, 0x7f00, 0x7f00), 1 << 25);
    assert_eq!(fraction((1 << 25) - 1, 300, (1 << 25) - 1), 300);
}

#[test]
fn the_third_marker_becomes_active_when_it_changes_and_the_view_follows_it() {
    let mut vp = zoomed(24);
    // the first one is only taken
    vp.mark_loop(frame(0x3000));
    assert_eq!(vp.reading().end_active, 0);
    vp.mark_loop(frame(0x4000));
    let r = vp.sync(FRAMES, WIDTH, 0, FRAMES);
    assert_eq!(r.end_active, 2);
    assert!(r.window.first <= frame(0x4000) && frame(0x4000) <= r.window.first + r.window.span);
    // START or END changed in the same draw goes before it
    vp.mark_loop(frame(0x4100));
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, FRAMES - 1).end_active, 1);
    // entering the page makes START active again, and the same third marker stays quiet
    vp.enter(FRAMES, WIDTH, 0, FRAMES - 1);
    vp.mark_loop(frame(0x4100));
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, FRAMES - 1).end_active, 0);
}

#[test]
fn a_new_sample_keeps_the_third_marker_so_that_its_next_turn_is_seen() {
    let mut vp = SampleViewport::new();
    // a page gives the third marker before its first call, which resets the view
    vp.mark_loop(100);
    vp.enter(FRAMES, WIDTH, 0, FRAMES);
    vp.mark_loop(100);
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, FRAMES).end_active, 0);
    vp.mark_loop(200);
    assert_eq!(vp.sync(FRAMES, WIDTH, 0, FRAMES).end_active, 2);
}
