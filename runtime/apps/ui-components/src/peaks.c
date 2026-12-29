/* core/ui-components: the peaks of the waveform (<dk/ui/widgets/peaks.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/widgets/peaks.h>

/* The peak of column x from the exact columns, the held window or the overview; 0 when no source covers it. */
static int column_peak(const dk_peaks_view *v, int use_exact, uint32_t bin_width, uint32_t x,
                       int32_t *omin, int32_t *omax)
{
    int32_t min = 0, max = 0;
    if (use_exact) {
        min = v->exact[x].min;
        max = v->exact[x].max;
    } else {
        uint32_t f0 = dk_frame_window_frame(&v->window, x);
        uint32_t f1 = dk_frame_window_frame(&v->window, x + 1);
        if (f1 <= f0) /* a short sample repeats a source bin across columns, with no holes */
            f1 = f0 + 1;
        if (v->held && v->held_cols && v->held_span && f0 >= v->held_first &&
            f1 - v->held_first <= v->held_span) {
            /* the held columns are a window of its own: its last column is held_cols - 1 */
            dk_frame_window held = {v->held_first, v->held_span, v->held_cols + 1};
            uint32_t c0 = (uint32_t)dk_frame_window_column(&held, f0);
            uint32_t c1 = (uint32_t)dk_frame_window_column(&held, f1 - 1);
            if (c1 >= v->held_cols)
                c1 = v->held_cols - 1;
            if (c0 > c1)
                c0 = c1;
            for (uint32_t i = c0; i <= c1; i++) {
                if (v->held[i].min < min)
                    min = v->held[i].min;
                if (v->held[i].max > max)
                    max = v->held[i].max;
            }
        } else {
            uint32_t lo = f0 / bin_width, hi = (f1 - 1) / bin_width;
            if (!(v->overview && v->bins))
                return 0;
            if (hi >= v->bins)
                hi = v->bins - 1;
            if (lo >= v->bins)
                lo = v->bins - 1;
            for (uint32_t i = lo; i <= hi; i++) {
                if (v->overview[i].min < min)
                    min = v->overview[i].min;
                if (v->overview[i].max > max)
                    max = v->overview[i].max;
            }
        }
    }
    *omin = min;
    *omax = max;
    return 1;
}

/* PROTOTYPE: the column of a frame, also outside the window. */
static int32_t fade_at(const dk_frame_window *w, uint32_t frame)
{
    int64_t at = (int64_t)frame - (int64_t)w->first;
    return (int32_t)(at * (int64_t)(w->columns - 1) / (int64_t)(w->span ? w->span : 1));
}

/* The peak of a column which can lie outside the window: then from the overview. */
static void any_peak(const dk_peaks_view *v, int use_exact, uint32_t bin_width, int32_t x,
                     int32_t *min, int32_t *max)
{
    *min = *max = 0;
    if (x >= 0 && x < (int32_t)v->window.columns) {
        column_peak(v, use_exact, bin_width, (uint32_t)x, min, max);
        return;
    }
    int64_t f0 = v->window.first + (int64_t)v->window.span * x / (int32_t)v->window.columns;
    int64_t f1 = v->window.first + (int64_t)v->window.span * (x + 1) / (int32_t)v->window.columns;
    if (!v->overview || f0 < 0)
        return;
    for (int64_t i = f0 / bin_width; i <= f1 / bin_width && i < (int64_t)v->bins; i++) {
        if (v->overview[i].min < *min)
            *min = v->overview[i].min;
        if (v->overview[i].max > *max)
            *max = v->overview[i].max;
    }
}

static void checker(const dk_canvas *c, int32_t x, int32_t top, int32_t bottom)
{
    for (int32_t y = top; y <= bottom; y++)
        if (!((x + y) & 1))
            c->fill_rect(c, x, y, x, y, 1);
}

/* One column of a faded waveform. White is what the loop plays, at its gain; the rest is weak. */
static void faded_column(const dk_canvas *c, const dk_peaks_view *v, int use_exact,
                         uint32_t bin_width, int32_t x, int32_t mid, int32_t top, int32_t bottom,
                         int32_t radius, int32_t gain_q8)
{
    const dk_crossfade_view *f = v->fade;
    const dk_frame_window *w = &v->window;
    int32_t ia = fade_at(w, f->in_first), ib = fade_at(w, f->in_end);
    int32_t oa = fade_at(w, f->out_first), ob = fade_at(w, f->out_end);
    int32_t loop_first = f->reverse ? oa : ib, loop_end = f->reverse ? ia : ob;
    int result = f->look == 4; /* the borrowed piece is drawn at the loop's end, not in its place */
    int32_t n = -1, d = 1;     /* the gain n / d; n < 0: not heard */
    if (x >= oa && x <= ob && ob > oa) {
        d = ob - oa;
        n = f->reverse ? x - oa : ob - x;
    } else if (!result && x >= ia && x <= ib && ib > ia) {
        d = ib - ia;
        n = f->reverse ? ib - x : x - ia;
    } else if (x >= loop_first && x <= loop_end) {
        n = 1;
    }
    if (n < 0) {
        if (f->weak == 1 && f->look != 5) { /* the outline */
            c->fill_rect(c, x, top, x, top, 1);
            c->fill_rect(c, x, bottom, x, bottom, 1);
        } else {
            checker(c, x, top, bottom);
        }
        return;
    }
    int32_t t = mid - (int32_t)((int64_t)(mid - top) * n / d);
    int32_t b = mid + (int32_t)((int64_t)(bottom - mid) * n / d);
    if (f->look == 5 && n < d) /* what the fade takes away stays as a ghost */
        checker(c, x, top, bottom);
    if (f->look == 5 && n < d) { /* a clear row between the ghost and what is heard */
        c->fill_rect(c, x, t - 1 < top ? top : t - 1, x, b + 1 > bottom ? bottom : b + 1, 0);
    }
    c->fill_rect(c, x, t, x, b, 1);
    if (result && x >= oa && x <= ob &&
        ob > oa) { /* the rising wave, as an outline over the falling one */
        int32_t min, max, up = d - n;
        any_peak(v, use_exact, bin_width,
                 x - (ob - ib) * (f->reverse ? 0 : 1) + (f->reverse ? ia - oa : 0), &min, &max);
        min = (int32_t)(((int64_t)min * gain_q8) >> 8);
        max = (int32_t)(((int64_t)max * gain_q8) >> 8);
        min = min < -32768 ? -32768 : min;
        max = max > 32767 ? 32767 : max;
        int32_t rt = mid - (int32_t)((int64_t)(max * radius / 32768) * up / d);
        int32_t rb = mid + (int32_t)((int64_t)(-min * radius / 32768) * up / d);
        if (up) { /* two rows thick, dark where it crosses the solid wave */
            int in_top = rt >= t, in_bottom = rb <= b;
            c->fill_rect(c, x, rt, x, rt, !in_top);
            c->fill_rect(c, x, rb, x, rb, !in_bottom);
        }
    }
}

void dk_peaks_draw(const dk_canvas *c, const dk_peaks_view *given, const dk_peaks_style *style)
{
    dk_peaks_view own = dk_peaks_view_make();
    const dk_peaks_view *view = &own;
    dk_peaks_style stock;
    uint32_t width, bin_width, gain = 256;
    int32_t h, mid, radius;
    int use_exact, draws;
    if (!c || !given || !c->fill_rect)
        return;
    if (!dk_ui_style_load(&own, sizeof own, given, DK_PEAKS_VIEW_SIZE_V1, "peaks_view"))
        return;
    stock = dk_peaks_style_stock();
    if (style &&
        !dk_ui_style_load(&stock, sizeof stock, style, DK_PEAKS_STYLE_SIZE_V1, "peaks_style"))
        return;
    style = &stock;
    width = view->window.columns;
    h = (int32_t)c->height;
    if (width < 2 || h < 8)
        return;
    bin_width =
        ((view->frames ? view->frames : 127) + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS;
    mid = (h - 1) / 2;
    radius = (h - 1) / 2 - style->margin;
    use_exact = view->exact && view->exact_cols == width;
    draws = use_exact || (view->held && view->held_cols && view->held_span) ||
            (view->overview && view->bins);
    if (!draws) {
        c->fill_rect(c, 0, mid, (int32_t)width - 1, mid,
                     1); /* the zero line: the region is there */
        return;
    }
    if (style->gain_max_q8 > 256) {
        uint32_t amp = 0;
        for (uint32_t x = 0; x < width; x++) {
            int32_t min, max;
            if (!column_peak(view, use_exact, bin_width, x, &min, &max))
                continue;
            if ((uint32_t)-min > amp)
                amp = (uint32_t)-min;
            if ((uint32_t)max > amp)
                amp = (uint32_t)max;
        }
        if (amp) {
            gain = 32767u * 256u / amp;
            if (gain < 256)
                gain = 256;
            if (gain > style->gain_max_q8)
                gain = style->gain_max_q8;
        }
    }
    for (uint32_t x = 0; x < width; x++) {
        int32_t min, max;
        if (!column_peak(view, use_exact, bin_width, x, &min, &max))
            continue;
        min = (int32_t)(((int64_t)min * (int32_t)gain) >> 8);
        max = (int32_t)(((int64_t)max * (int32_t)gain) >> 8);
        min = min < -32768 ? -32768 : min;
        max = max > 32767 ? 32767 : max;
        if (view->fade)
            faded_column(c, view, use_exact, bin_width, (int32_t)x, mid, mid - max * radius / 32768,
                         mid - min * radius / 32768, radius, (int32_t)gain);
        else
            c->fill_rect(c, (int32_t)x, mid - max * radius / 32768, (int32_t)x,
                         mid - min * radius / 32768, 1);
    }
}
