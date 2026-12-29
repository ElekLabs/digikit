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

/* PROTOTYPE: hatches the part of column x, between `top` and `bottom`, that lies in the triangle over the piece [first, end). The right
   angle stands on the last row at the marker (`end`, or `first` when `reverse`); the slanted edge runs from the marker at the top row
   to the other end of the piece at the bottom row. Every other pixel of the wave goes dark. */
static void hatch(const dk_canvas *c, const dk_frame_window *w, uint32_t first, uint32_t end,
                  int reverse, int32_t x, int32_t top, int32_t bottom)
{
    int64_t span = w->span ? w->span : 1, cols = (int64_t)w->columns - 1;
    int64_t a = ((int64_t)first - w->first) * cols / span;
    int64_t b = ((int64_t)end - w->first) * cols / span;
    int32_t last = (int32_t)c->height - 1;
    if (b <= a || x < a || x > b)
        return;
    int64_t near = reverse ? b - x : x - a; /* 0 at the thin end, b - a at the marker */
    int32_t edge = last - (int32_t)(near * last / (b - a));
    for (int32_t y = edge > top ? edge : top; y <= bottom; y++)
        if ((x + y) & 1)
            c->fill_rect(c, x, y, x, y, 0);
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
        c->fill_rect(c, (int32_t)x, mid - max * radius / 32768, (int32_t)x,
                     mid - min * radius / 32768, 1);
        if (view->fade) {
            const dk_peaks_fade *f = view->fade;
            hatch(c, &view->window, f->in_first, f->in_end, f->reverse, (int32_t)x,
                  mid - max * radius / 32768, mid - min * radius / 32768);
            hatch(c, &view->window, f->out_first, f->out_end, f->reverse, (int32_t)x,
                  mid - max * radius / 32768, mid - min * radius / 32768);
        }
    }
}
