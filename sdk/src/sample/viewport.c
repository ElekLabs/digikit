/* The sample viewport (<dk/ui/controls/sample_viewport.h>): which part of a sample of `frames` frames a plot of `width` columns shows, and which of the markers (START, END and a
   third one, the loop start) the zoom and the scroll follow. It owns the first visible frame, the zoom step and the active marker, all in the caller's 32 bytes; the one static
   here is the mark of the refusals already logged. Integer arithmetic only; it knows no service, device or parameter.

   - Zoom step z is the ratio 2^(z/8): step 0 shows the whole sample, the last step one frame per column. The zoom keeps the active marker at its place in the plot; a marker
     outside the view is brought to the centre.
   - The active marker is START when the page is entered, then the marker that was changed last (START when START and END changed at once, and either of them before the third).
   - The first third marker ever given is only taken; a later one that differs becomes the active marker. A reset keeps the last one given.
   - When the active marker leaves the view the view follows by the distance it moved past the edge, so the marker stays at the edge. A move larger than the view centres it.
   - A new sample length or plot width resets the view to the whole sample and START.

   The view is `first` to `first + span`, so a marker at the end of the sample (frame `frames`) is inside it. */
#include "fraction.h"
#include <dk/core/log.h>
#include <dk/runtime/gen/imports.h>
#include <dk/shared/log_kinds.h>
#include <dk/ui/controls/sample_viewport.h>
#include <dk/ui/widgets/range_markers.h> /* dk_range_mark, the active marker */

/* The layout of a state, checked at each call but `init`: its size and its version. */
enum { STATE_SIZE = 32, STATE_VERSION = 2 };
/* The END word of the last frame: START and END words run from 0 to this. */
enum { WORD_FULL = 0x7f00 };
/* The largest zoom step (16 doublings). */
enum { STEPS_MAX = 128 };
/* The error flag of a log event (dkrt_sdk::logk::F_ERROR). */
enum { LOG_F_ERROR = 1 };
/* The calls, the `call` argument of the VIEWPORT_REFUSED event. */
enum { CALL_INIT = 1, CALL_ENTER, CALL_SYNC, CALL_ZOOM, CALL_LOOP };

#define NO_LOOP 0xffffffffu

typedef struct viewport {
    uint16_t size, version;
    uint32_t frames;
    uint16_t width, step;
    uint32_t first, start, end;
    uint32_t third;  /* NO_LOOP: none was ever given */
    uint32_t active; /* a dk_range_mark */
} viewport;
_Static_assert(sizeof(viewport) == sizeof(dk_sample_viewport), "viewport state layout");
_Static_assert(STATE_SIZE == sizeof(viewport), "viewport state size");

static uint32_t said; /* one bit for each cause logged */

/* The status unchanged; a refusal is logged once for its cause, so a page that draws every pass logs a bad state once. */
static int32_t __attribute__((noinline)) reported(int32_t status, uint32_t call)
{
    if (status < 0 && !(said & (1u << -status))) {
        uint32_t a[5] = {(uint32_t)-status, call, 0, 0, 0};
        said |= 1u << -status;
        dk_log_event(DK_LOG_VIEWPORT_REFUSED, LOG_F_ERROR, a);
    }
    return status;
}

/* Is the header one this layout can use? The version is read first, since a newer layout has a size of its own. A state of all zeros was never set up. */
static int32_t check(const viewport *v)
{
    if (!v)
        return DK_SAMPLE_VIEWPORT_E_NULL;
    if (v->version > STATE_VERSION)
        return DK_SAMPLE_VIEWPORT_E_VERSION;
    if (v->version < STATE_VERSION || v->size < STATE_SIZE)
        return DK_SAMPLE_VIEWPORT_E_UNINIT;
    return 0;
}

static viewport fresh(void)
{
    viewport v = {STATE_SIZE, STATE_VERSION, 0, 0, 0, 0, 0, 0, NO_LOOP, DK_RANGE_START};
    return v;
}

static uint32_t marker(const viewport *v)
{
    return v->active == DK_RANGE_END ? v->end : v->active == DK_RANGE_LOOP ? v->third : v->start;
}

/* The Q8 ratio of zoom step z: 256 * 2^(z/8). */
static uint32_t ratio_q8(uint32_t z)
{
    static const uint16_t eighth[8] = {256, 279, 304, 332, 362, 395, 431, 470};
    return (uint32_t)eighth[z % 8] << (z / 8);
}

/* The visible frames at zoom step z before the one-frame-per-column floor. */
static uint32_t __attribute__((noinline)) span_at(const viewport *v, uint32_t z)
{
    return dk_sample_fraction(v->frames, 256, ratio_q8(z));
}

/* The fewest frames the view shows: one for each column (one at all while the width is 0). */
static uint32_t least(const viewport *v)
{
    uint32_t columns = v->width ? v->width : 1;
    return v->frames < columns ? v->frames : columns;
}

/* The visible frames at the zoom step, never fewer than one frame per column. */
static uint32_t span_of(const viewport *v)
{
    uint32_t span = span_at(v, v->step), floor = least(v);
    return span > floor ? span : floor;
}

/* The step at which the view shows one frame per column. */
static uint32_t last_step(const viewport *v)
{
    uint32_t floor = least(v), z = 0;
    while (z < STEPS_MAX && span_at(v, z) > floor)
        z++;
    return z;
}

/* `first` held to the sample: the view of `span` frames stays inside 0 to `frames`. */
static uint32_t fit_first(const viewport *v, uint32_t first, uint32_t span)
{
    uint32_t last = v->frames - span;
    return first < last ? first : last;
}

static uint32_t minus_floor(uint32_t a, uint32_t b)
{
    return a > b ? a - b : 0;
}

/* Centres the view of `span` frames on `at` when it is outside. */
static void bring_in(viewport *v, uint32_t at, uint32_t span)
{
    if (at < v->first || at - v->first > span)
        v->first = fit_first(v, minus_floor(at, span / 2), span);
}

/* Moves the view so the marker `at`, moved from `before`, is inside it: at the edge it left by, or at the centre after a move larger than the view. */
static void follow(viewport *v, uint32_t at, uint32_t before, uint32_t span)
{
    if (at >= v->first && at - v->first <= span)
        return;
    if ((at > before ? at - before : before - at) > span)
        bring_in(v, at, span);
    else if (at < v->first)
        v->first = fit_first(v, at, span);
    else
        v->first = fit_first(v, at - span, span);
}

/* `sync` (or `enter`, when `entering`) without the reading. */
static void take(viewport *v, int entering, const dk_sample_viewport_in *in)
{
    uint16_t width = (uint16_t)(in->width < 0xffffu ? in->width : 0xffffu);
    uint32_t start = in->start_frame, end = in->end_frame, before;
    if (in->frames != v->frames || width != v->width) {
        /* a new sample or width: the whole sample at START, with these markers */
        uint32_t third = v->third;
        *v = fresh();
        v->frames = in->frames;
        v->width = width;
        v->start = start;
        v->end = end;
        v->third = third;
        return;
    }
    if (entering || start != v->start) {
        v->active = DK_RANGE_START;
        before = v->start;
    } else if (end != v->end) {
        v->active = DK_RANGE_END;
        before = v->end;
    } else {
        v->start = start;
        v->end = end;
        return;
    }
    v->start = start;
    v->end = end;
    if (entering)
        bring_in(v, marker(v), span_of(v));
    else
        follow(v, marker(v), before, span_of(v));
}

/* The view as of the last call. */
static dk_sample_viewport_out reading(const viewport *v)
{
    uint32_t span = span_of(v), words = 1;
    dk_sample_viewport_out out;
    out.window.first = v->first;
    out.window.span = span;
    out.window.columns = v->width;
    out.end_active = v->active;
    out.ratio_q8 = span ? dk_sample_fraction(v->frames, 256, span) : 256;
    if (span && v->width)
        words = dk_sample_fraction(WORD_FULL, span, v->frames) / v->width;
    out.word_per_column = words ? words : 1;
    return out;
}

int32_t dk_sample_viewport_init(dk_sample_viewport *vp)
{
    if (!vp)
        return reported(DK_SAMPLE_VIEWPORT_E_NULL, CALL_INIT);
    *(viewport *)(void *)vp = fresh();
    return 0;
}

int32_t dk_sample_viewport_enter(dk_sample_viewport *vp, const dk_sample_viewport_in *in)
{
    viewport *v = (viewport *)(void *)vp;
    int32_t status = in ? check(v) : DK_SAMPLE_VIEWPORT_E_NULL;
    if (status == 0)
        take(v, 1, in);
    return reported(status, CALL_ENTER);
}

int32_t dk_sample_viewport_loop(dk_sample_viewport *vp, uint32_t frame)
{
    viewport *v = (viewport *)(void *)vp;
    int32_t status = check(v);
    if (status == 0) {
        uint32_t before = v->third;
        v->third = frame;
        /* the first one, and one before any sample, is only taken */
        if (v->frames != 0 && before != NO_LOOP && before != frame) {
            v->active = DK_RANGE_LOOP;
            follow(v, frame, before, span_of(v));
        }
    }
    return reported(status, CALL_LOOP);
}

int32_t dk_sample_viewport_sync(dk_sample_viewport *vp, const dk_sample_viewport_in *in,
                                dk_sample_viewport_out *out)
{
    viewport *v = (viewport *)(void *)vp;
    int32_t status = in ? check(v) : DK_SAMPLE_VIEWPORT_E_NULL;
    if (status == 0)
        take(v, 0, in);
    if (!out)
        return reported(DK_SAMPLE_VIEWPORT_E_NULL, CALL_SYNC);
    if (status == 0) {
        *out = reading(v);
    } else {
        dk_sample_viewport_out zero = {{0, 0, 0}, 0, 0, 0};
        *out = zero; /* the caller reads no stale view */
    }
    return reported(status, CALL_SYNC);
}

int32_t dk_sample_viewport_zoom(dk_sample_viewport *vp, int32_t delta)
{
    viewport *v = (viewport *)(void *)vp;
    int32_t status = check(v);
    if (status == 0 && v->frames != 0) {
        uint32_t first = v->first, span = span_of(v), at = marker(v), new_span, offset, step;
        uint32_t size = delta < 0 ? 0u - (uint32_t)delta : (uint32_t)delta, end = last_step(v);
        if (delta < 0)
            step = minus_floor(v->step, size);
        else
            step = size > end - (v->step < end ? v->step : end) ? end : v->step + size;
        v->step = (uint16_t)(step < end ? step : end);
        new_span = span_of(v);
        offset = at >= first && at - first <= span ? dk_sample_fraction(at - first, new_span, span)
                                                   : new_span / 2;
        v->first = fit_first(v, minus_floor(at, offset), new_span);
    }
    return reported(status, CALL_ZOOM);
}

uint32_t dk_frame_window_frame_of_word(uint32_t frames, uint32_t word)
{
    return dk_sample_fraction(frames, word < WORD_FULL ? word : WORD_FULL, WORD_FULL);
}
