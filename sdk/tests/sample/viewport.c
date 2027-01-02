/* Host test of the sample viewport (sdk/src/sample/viewport.c): the zoom and scroll, the three markers, the checks of the caller's state and the once-a-cause log of a
   refusal. The source is included, so that a case can read the private state and write a header that no call writes. */
#include <assert.h>
#include <stdint.h>
#include <string.h>
#include "../../src/sample/viewport.c"

static uint32_t logged_n, logged[8][5];
static uint32_t logged_kind, logged_flags;
void dk_log_event(uint32_t kind, uint32_t flags, const uint32_t *a)
{
    assert(logged_n < 8);
    logged_kind = kind;
    logged_flags = flags;
    memcpy(logged[logged_n++], a, sizeof logged[0]);
}

#define FRAMES 48000u
#define WIDTH 95u

typedef dk_sample_viewport vp_t;
typedef dk_sample_viewport_out out_t;

static viewport *state(vp_t *vp)
{
    return (viewport *)(void *)vp;
}

static dk_sample_viewport_in in_of(uint32_t frames, uint32_t width, uint32_t start, uint32_t end)
{
    dk_sample_viewport_in in = {frames, width, start, end};
    return in;
}

static void enter(vp_t *vp, uint32_t frames, uint32_t width, uint32_t start, uint32_t end)
{
    dk_sample_viewport_in in = in_of(frames, width, start, end);
    assert(dk_sample_viewport_enter(vp, &in) == 0);
}

static out_t sync_of(vp_t *vp, uint32_t frames, uint32_t width, uint32_t start, uint32_t end)
{
    dk_sample_viewport_in in = in_of(frames, width, start, end);
    out_t out;
    assert(dk_sample_viewport_sync(vp, &in, &out) == 0);
    return out;
}

static out_t sync_at(vp_t *vp, uint32_t start, uint32_t end)
{
    return sync_of(vp, FRAMES, WIDTH, start, end);
}

static out_t view_of(vp_t *vp)
{
    return reading(state(vp));
}

static vp_t initialised(void)
{
    vp_t vp;
    memset(&vp, 0, sizeof vp);
    assert(dk_sample_viewport_init(&vp) == 0);
    return vp;
}

static vp_t entered(void)
{
    vp_t vp = initialised();
    enter(&vp, FRAMES, WIDTH, 0, FRAMES);
    return vp;
}

static vp_t zoomed(int32_t steps)
{
    vp_t vp = entered();
    assert(dk_sample_viewport_zoom(&vp, steps) == 0);
    return vp;
}

static void zoom(vp_t *vp, int32_t steps)
{
    assert(dk_sample_viewport_zoom(vp, steps) == 0);
}

/* The column of frame `at` in the plot (the drawing's rule). */
static uint32_t column(out_t r, uint32_t at)
{
    return (at - r.window.first) * (r.window.columns - 1) / r.window.span;
}

static int shows(out_t r, uint32_t at)
{
    return at >= r.window.first && at - r.window.first <= r.window.span;
}

static uint32_t apart(uint32_t a, uint32_t b)
{
    return a > b ? a - b : b - a;
}

static uint32_t frame(uint32_t word)
{
    return dk_frame_window_frame_of_word(FRAMES, word);
}

static int same_out(out_t a, out_t b)
{
    return memcmp(&a, &b, sizeof a) == 0;
}

static void a_new_viewport_shows_the_whole_sample_with_start_active(void)
{
    vp_t vp = entered();
    out_t r = view_of(&vp);
    assert(r.window.first == 0 && r.window.span == FRAMES && r.end_active == 0 &&
           r.ratio_q8 == 256);
    vp = initialised(); /* seen nothing: one frame with no columns */
    r = view_of(&vp);
    assert(r.window.first == 0 && r.window.span == 0 && r.word_per_column == 1);
}

static void a_zoom_step_is_the_eighth_root_of_two(void)
{
    vp_t vp = zoomed(8);
    assert(view_of(&vp).window.span == FRAMES / 2);
    vp = zoomed(24);
    assert(view_of(&vp).window.span == 6000 && view_of(&vp).ratio_q8 == 2048);
    vp = zoomed(1);
    assert(view_of(&vp).window.span == FRAMES * 256 / 279);
}

static void zoom_stops_at_one_frame_per_column_and_at_the_whole_sample(void)
{
    vp_t vp = zoomed(1000), none;
    assert(view_of(&vp).window.span == WIDTH);
    out_t last = view_of(&vp);
    zoom(&vp, 1);
    assert(same_out(view_of(&vp), last));
    zoom(&vp, -1); /* the turns past the end are not stored */
    assert(view_of(&vp).window.span > WIDTH);
    zoom(&vp, -1000);
    assert(view_of(&vp).window.span == FRAMES);
    zoom(&vp, INT32_MAX);
    assert(view_of(&vp).window.span == WIDTH);
    zoom(&vp, INT32_MIN);
    assert(view_of(&vp).window.span == FRAMES);
    vp_t brief = initialised(); /* a sample shorter than the plot cannot zoom */
    enter(&brief, 60, WIDTH, 0, 60);
    zoom(&brief, 40);
    assert(view_of(&brief).window.span == 60);
    none = initialised(); /* zoom before any sample does nothing */
    vp_t before = none;
    zoom(&none, 5);
    assert(memcmp(&none, &before, sizeof none) == 0);
}

static void zoom_keeps_the_active_marker_where_it_is_on_the_plot(void)
{
    vp_t vp = zoomed(24);
    sync_at(&vp, 20000, FRAMES);
    uint32_t at = column(view_of(&vp), 20000);
    zoom(&vp, 8);
    assert(view_of(&vp).window.span == 3000 && apart(column(view_of(&vp), 20000), at) <= 1);
    zoom(&vp, -8);
    assert(apart(column(view_of(&vp), 20000), at) <= 1);
}

static void zoom_brings_a_marker_outside_the_view_to_the_centre(void)
{
    vp_t vp = zoomed(24);
    sync_at(&vp, 20000, FRAMES);
    sync_at(&vp, 20000, 30000);
    assert(shows(view_of(&vp), 30000));
    vp = zoomed(24); /* the view was scrolled by END, START is then the one a zoom keeps */
    sync_at(&vp, 0, 40000);
    sync_at(&vp, 0, 40000);
    state(&vp)->active = DK_RANGE_START;
    zoom(&vp, 8);
    assert(view_of(&vp).window.span == 3000 && view_of(&vp).window.first == 0);
}

static void the_active_marker_is_start_on_entry_then_the_one_turned_last(void)
{
    vp_t vp = zoomed(24);
    assert(view_of(&vp).end_active == 0);
    assert(sync_at(&vp, 0, 47000).end_active == 1);
    assert(sync_at(&vp, 0, 47000).end_active == 1); /* nothing changed: it stays */
    assert(sync_at(&vp, 100, 47000).end_active == 0);
    assert(sync_at(&vp, 200, 46000).end_active == 0); /* START wins when both changed */
    sync_at(&vp, 200, 46000);
    assert(sync_at(&vp, 200, 45000).end_active == 1);
    enter(&vp, FRAMES, WIDTH, 200, 45000);
    assert(view_of(&vp).end_active == 0);
}

static void the_view_follows_a_marker_that_leaves_it_and_keeps_it_at_the_edge(void)
{
    vp_t vp = zoomed(24); /* span 6000, first 0 */
    sync_at(&vp, 5500, FRAMES);
    out_t r = sync_at(&vp, 6400, FRAMES);
    assert(r.window.first == 400 && r.window.span == 6000 && column(r, 6400) == WIDTH - 1);
    assert(sync_at(&vp, 6410, FRAMES).window.first == 410);
    assert(sync_at(&vp, 3000, FRAMES).window.first == 410); /* inside the view: no scroll */
    r = sync_at(&vp, 100, FRAMES);
    assert(r.window.first == 100 && column(r, 100) == 0);
}

static void a_move_larger_than_the_view_centres_the_marker(void)
{
    vp_t vp = zoomed(24);
    assert(sync_at(&vp, 20000, FRAMES).window.first == 20000 - 3000);
    out_t r = sync_at(&vp, 20000, FRAMES - 100); /* less than a view away: at the right edge */
    assert(r.window.first == FRAMES - 100 - r.window.span);
    assert(sync_at(&vp, 20000, 30000).window.first == 30000 - 3000);
    assert(sync_at(&vp, 100, FRAMES - 100).window.first == 0);
}

static void the_view_stays_inside_the_sample(void)
{
    static const uint32_t ends[] = {FRAMES, 47999, 0, 1}, starts[] = {FRAMES, 0, 24000};
    vp_t vp = zoomed(24);
    for (int i = 0; i < 4; i++) {
        out_t r = sync_at(&vp, 0, ends[i]);
        assert(r.window.first + r.window.span <= FRAMES);
    }
    for (int i = 0; i < 3; i++) {
        out_t r = sync_at(&vp, starts[i], 0);
        assert(r.window.first + r.window.span <= FRAMES);
    }
}

static void a_new_sample_or_width_resets_to_the_whole_view(void)
{
    vp_t vp = zoomed(24);
    sync_at(&vp, 20000, FRAMES);
    out_t r = sync_of(&vp, 10000, WIDTH, 0, 10000);
    assert(r.window.first == 0 && r.window.span == 10000 && r.end_active == 0);
    vp = zoomed(24);
    r = sync_of(&vp, FRAMES, 64, 0, FRAMES);
    assert(r.window.first == 0 && r.window.span == FRAMES);
}

static void entering_brings_start_into_view(void)
{
    vp_t vp = zoomed(24); /* END was the marker last time: the view sits at the right end */
    sync_at(&vp, 0, FRAMES - 10);
    assert(view_of(&vp).window.first == FRAMES - 10 - view_of(&vp).window.span);
    uint32_t start = frame(0x2400);
    enter(&vp, FRAMES, WIDTH, start, FRAMES);
    out_t r = view_of(&vp);
    assert(r.end_active == 0 && r.window.first == start - r.window.span / 2);
    enter(&vp, FRAMES, WIDTH, start + 100, FRAMES); /* in view: left as it is */
    assert(view_of(&vp).window.first == r.window.first);
}

static void start_36_end_127_at_x8_shows_the_active_marker_on_both_orders(void)
{
    uint32_t start = frame(36 << 8), end = frame(127 << 8);
    assert(start == 13606 && end == FRAMES);
    vp_t vp = zoomed(24);
    out_t r = sync_at(&vp, start, end);
    assert(r.window.span == 6000 && shows(r, start) && r.end_active == 0);
    vp = zoomed(24);
    sync_at(&vp, start, end - 300);
    r = sync_at(&vp, start, end);
    assert(r.end_active == 1 && end - r.window.first <= r.window.span &&
           column(r, end) == WIDTH - 1);
    enter(&vp, FRAMES, WIDTH, start, end);
    assert(shows(view_of(&vp), start));
}

static void a_sync_with_the_same_inputs_changes_nothing(void)
{
    vp_t vp = zoomed(24);
    out_t a = sync_at(&vp, 30000, FRAMES);
    vp_t before = vp;
    out_t b = sync_at(&vp, 30000, FRAMES);
    assert(same_out(a, b) && memcmp(&before, &vp, sizeof vp) == 0);
    vp_t twice = vp, once = vp;
    enter(&twice, FRAMES, WIDTH, 30000, FRAMES);
    enter(&twice, FRAMES, WIDTH, 30000, FRAMES);
    enter(&once, FRAMES, WIDTH, 30000, FRAMES);
    assert(memcmp(&twice, &once, sizeof once) == 0);
}

static void a_column_is_worth_the_words_it_spans(void)
{
    vp_t vp = entered();
    assert(view_of(&vp).word_per_column == WORD_FULL / WIDTH);
    vp = zoomed(24);
    assert(view_of(&vp).word_per_column == WORD_FULL / 8 / WIDTH);
    vp = zoomed(1000);
    assert(view_of(&vp).word_per_column == 1); /* never 0 */
}

static void a_marker_is_the_frame_of_the_whole_word(void)
{
    assert(frame(0) == 0 && frame(WORD_FULL) == FRAMES);
    assert(frame(0x24ff) > frame(0x2400)); /* the low byte counts */
    assert(frame(0xffff) == FRAMES);
    assert(dk_frame_window_frame_of_word(0xffffffffu, WORD_FULL) == 0xffffffffu);
}

static void the_header_is_read_version_first(void)
{
    vp_t vp = initialised();
    viewport *v = state(&vp);
    assert(check(v) == 0);
    v->version = STATE_VERSION + 1;
    v->size = STATE_SIZE + 8;
    assert(check(v) == DK_SAMPLE_VIEWPORT_E_VERSION);
    v->size = STATE_SIZE - 4;
    assert(check(v) == DK_SAMPLE_VIEWPORT_E_VERSION);
    v->version = 0;
    assert(check(v) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    v->version = STATE_VERSION;
    v->size = STATE_SIZE - 4;
    assert(check(v) == DK_SAMPLE_VIEWPORT_E_UNINIT);
}

static void the_third_marker_becomes_active_when_it_changes_and_the_view_follows_it(void)
{
    vp_t vp = zoomed(24);
    assert(dk_sample_viewport_loop(&vp, frame(0x3000)) == 0); /* the first one is only taken */
    assert(view_of(&vp).end_active == 0);
    dk_sample_viewport_loop(&vp, frame(0x4000));
    out_t r = sync_at(&vp, 0, FRAMES);
    assert(r.end_active == 2 && shows(r, frame(0x4000)));
    dk_sample_viewport_loop(
        &vp, frame(0x4100)); /* START or END changed in the same draw goes before it */
    assert(sync_at(&vp, 0, FRAMES - 1).end_active == 1);
    enter(&vp, FRAMES, WIDTH, 0, FRAMES - 1);
    dk_sample_viewport_loop(&vp, frame(0x4100));
    assert(sync_at(&vp, 0, FRAMES - 1).end_active == 0);
}

static void a_new_sample_keeps_the_third_marker_so_that_its_next_turn_is_seen(void)
{
    vp_t vp = initialised();
    dk_sample_viewport_loop(&vp, 100); /* before the first call, which resets the view */
    enter(&vp, FRAMES, WIDTH, 0, FRAMES);
    dk_sample_viewport_loop(&vp, 100);
    assert(sync_at(&vp, 0, FRAMES).end_active == 0);
    dk_sample_viewport_loop(&vp, 200);
    assert(sync_at(&vp, 0, FRAMES).end_active == 2);
}

static void the_calls_reach_one_state(void)
{
    vp_t vp = initialised();
    assert(sync_at(&vp, 0, FRAMES).window.span == FRAMES);
    zoom(&vp, 24);
    /* synced: START leaves the view, which follows it; entered: START is brought in */
    assert(sync_at(&vp, 6000, FRAMES).window.first == 0);
    assert(sync_at(&vp, 6400, FRAMES).window.first == 400);
    enter(&vp, FRAMES, WIDTH, 40000, FRAMES);
    assert(sync_at(&vp, 40000, FRAMES).window.first == 37000);
}

static void init_is_idempotent_and_writes_the_header(void)
{
    vp_t vp = initialised(), first = vp;
    assert(dk_sample_viewport_init(&vp) == 0);
    assert(memcmp(&vp, &first, sizeof vp) == 0 && check(state(&vp)) == 0);
}

static void a_state_that_was_not_initialised_is_refused_and_changes_nothing(void)
{
    vp_t zero = {{0}}, before = {{0}};
    dk_sample_viewport_in in = in_of(FRAMES, WIDTH, 0, FRAMES);
    out_t out = {{0, 0, 0}, 0, 9, 0}, none = {{0, 0, 0}, 0, 0, 0};
    said = 0;
    assert(dk_sample_viewport_sync(&zero, &in, &out) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    assert(dk_sample_viewport_enter(&zero, &in) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    assert(dk_sample_viewport_zoom(&zero, 3) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    assert(dk_sample_viewport_loop(&zero, 3) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    assert(memcmp(&zero, &before, sizeof zero) == 0 && same_out(out, none));
}

static void a_newer_version_is_refused(void)
{
    vp_t vp = initialised();
    state(&vp)->version = STATE_VERSION + 1;
    vp_t before = vp;
    dk_sample_viewport_in in = in_of(FRAMES, WIDTH, 0, FRAMES);
    out_t out;
    assert(dk_sample_viewport_sync(&vp, &in, &out) == DK_SAMPLE_VIEWPORT_E_VERSION);
    assert(memcmp(&vp, &before, sizeof vp) == 0);
}

static void a_null_pointer_is_refused(void)
{
    vp_t vp = initialised();
    dk_sample_viewport_in in = {0, 0, 0, 0};
    out_t out = {{1, 1, 1}, 1, 1, 1}, none = {{0, 0, 0}, 0, 0, 0};
    assert(dk_sample_viewport_init(0) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(dk_sample_viewport_sync(0, &in, &out) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(same_out(out, none));
    assert(dk_sample_viewport_sync(&vp, 0, &out) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(dk_sample_viewport_sync(&vp, &in, 0) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(dk_sample_viewport_enter(&vp, 0) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(dk_sample_viewport_loop(0, 3) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(dk_sample_viewport_zoom(0, 3) == DK_SAMPLE_VIEWPORT_E_NULL);
}

static void each_cause_is_logged_once(void)
{
    said = 0;
    logged_n = 0;
    reported(DK_SAMPLE_VIEWPORT_E_NULL, CALL_INIT);
    reported(DK_SAMPLE_VIEWPORT_E_NULL, CALL_INIT);
    reported(DK_SAMPLE_VIEWPORT_E_UNINIT, CALL_SYNC);
    reported(DK_SAMPLE_VIEWPORT_E_VERSION, CALL_SYNC);
    reported(DK_SAMPLE_VIEWPORT_E_UNINIT, CALL_ZOOM);
    assert(logged_n == 3);
}

static void the_event_names_the_cause_and_the_call(void)
{
    said = 0;
    logged_n = 0;
    assert(reported(0, CALL_SYNC) == 0 && logged_n == 0);
    for (int32_t status = -1; status >= -3; status--)
        assert(reported(status, CALL_ZOOM) == status);
    for (uint32_t i = 0; i < 3; i++)
        assert(logged[i][0] == i + 1 && logged[i][1] == CALL_ZOOM);
    assert(logged_kind == DK_LOG_VIEWPORT_REFUSED && logged_flags == DK_LOG_F_ERROR);
}

static void a_page_that_draws_with_a_bad_state_every_pass_logs_once(void)
{
    vp_t zero = {{0}};
    dk_sample_viewport_in in = in_of(FRAMES, WIDTH, 0, FRAMES);
    out_t out;
    said = 0;
    logged_n = 0;
    for (int i = 0; i < 5; i++)
        assert(dk_sample_viewport_sync(&zero, &in, &out) == DK_SAMPLE_VIEWPORT_E_UNINIT);
    assert(logged_n == 1 && logged[0][0] == 2 && logged[0][1] == CALL_SYNC);
    assert(dk_sample_viewport_init(0) == DK_SAMPLE_VIEWPORT_E_NULL);
    assert(logged_n == 2 && logged[1][0] == 1 && logged[1][1] == CALL_INIT);
    assert(dk_sample_viewport_zoom(&zero, 1) == DK_SAMPLE_VIEWPORT_E_UNINIT && logged_n == 2);
}

int main(void)
{
    a_new_viewport_shows_the_whole_sample_with_start_active();
    a_zoom_step_is_the_eighth_root_of_two();
    zoom_stops_at_one_frame_per_column_and_at_the_whole_sample();
    zoom_keeps_the_active_marker_where_it_is_on_the_plot();
    zoom_brings_a_marker_outside_the_view_to_the_centre();
    the_active_marker_is_start_on_entry_then_the_one_turned_last();
    the_view_follows_a_marker_that_leaves_it_and_keeps_it_at_the_edge();
    a_move_larger_than_the_view_centres_the_marker();
    the_view_stays_inside_the_sample();
    a_new_sample_or_width_resets_to_the_whole_view();
    entering_brings_start_into_view();
    start_36_end_127_at_x8_shows_the_active_marker_on_both_orders();
    a_sync_with_the_same_inputs_changes_nothing();
    a_column_is_worth_the_words_it_spans();
    a_marker_is_the_frame_of_the_whole_word();
    the_header_is_read_version_first();
    the_third_marker_becomes_active_when_it_changes_and_the_view_follows_it();
    a_new_sample_keeps_the_third_marker_so_that_its_next_turn_is_seen();
    the_calls_reach_one_state();
    init_is_idempotent_and_writes_the_header();
    a_state_that_was_not_initialised_is_refused_and_changes_nothing();
    a_newer_version_is_refused();
    a_null_pointer_is_refused();
    each_cause_is_logged_once();
    the_event_names_the_cause_and_the_call();
    a_page_that_draws_with_a_bad_state_every_pass_logs_once();
    return 0;
}
