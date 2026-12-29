/* PROTOTYPE (lane/xfade-look, never merged): the loop crossfade on a waveform (<dk/ui/widgets/crossfade.h>). */
#include "ui_components.h"
#include <dk/ui/widgets/crossfade.h>

/* the column of a frame, also outside the window (the dots are clipped) */
static int32_t fade_column(const dk_frame_window *w, uint32_t frame)
{
    int64_t at = (int64_t)frame - (int64_t)w->first;
    return (int32_t)(at * (int64_t)(w->columns - 1) / (int64_t)(w->span ? w->span : 1));
}

static void fade_dot(const dk_canvas *c, int32_t x, int32_t y, int32_t color)
{
    if (x >= 0 && y >= 0 && x < (int32_t)c->width && y < (int32_t)c->height)
        c->fill_rect(c, x, y, x, y, color);
}

/* A straight line of the gain over columns [a, b]. Two passes: the clear halo, then the line. */
static void fade_ramp(const dk_canvas *c, int32_t a, int32_t b, int rising)
{
    int32_t h = (int32_t)c->height - 1, w = b - a;
    if (w < 2) /* under three columns a ramp reads as a second marker */
        return;
    for (int pass = 0; pass < 2; pass++) {
        int32_t last = -1;
        for (int32_t i = a < -1 ? -1 - a : 0; i <= w && a + i <= (int32_t)c->width; i++) {
            int32_t up = (int32_t)(((int64_t)i * h + w / 2) / w), y = rising ? h - up : up;
            int32_t lo = y, hi = y;
            if (last >= 0 && last < y)
                lo = last + 1;
            else if (last > y)
                hi = last - 1;
            for (int32_t p = lo; p <= hi; p++) {
                if (pass == 0) {
                    for (int32_t d = -1; d <= 1; d++) {
                        fade_dot(c, a + i + d, p, 0);
                        fade_dot(c, a + i, p + d, 0);
                    }
                } else {
                    fade_dot(c, a + i, p, 1);
                }
            }
            last = y;
        }
    }
}

void dk_crossfade_draw(const dk_canvas *c, const dk_crossfade_view *f)
{
    const dk_frame_window *w = &f->window;
    int32_t ia = fade_column(w, f->in_first), ib = fade_column(w, f->in_end);
    int32_t oa = fade_column(w, f->out_first), ob = fade_column(w, f->out_end);
    if (f->look == 0) {
        fade_ramp(c, ia, ib, !f->reverse);
        fade_ramp(c, oa, ob, f->reverse);
    } else if (f->look == 1) {
        for (int32_t x = 0; x < (int32_t)c->width; x++)
            for (int32_t y = 0; y < (int32_t)c->height; y++) {
                if (x >= ia && x < ib && ((x + y) & 1))
                    fade_dot(c, x, y, 0); /* the borrowed piece: half as bright */
                if (x >= oa && x < ob && !(x & 1) && !(y & 1))
                    fade_dot(c, x, y, 1); /* the end of the loop: on a dotted ground */
            }
    }
}

void dk_crossfade_rail_draw(const dk_canvas *c, const dk_crossfade_view *f)
{
    int32_t y = (int32_t)c->height - 1;
    int32_t ia = fade_column(&f->window, f->in_first), ib = fade_column(&f->window, f->in_end);
    int32_t from = f->reverse ? ia + 1 : ia, to = f->reverse ? ib : ib - 1;
    if (f->look != 2 || f->in_end <= f->in_first)
        return;
    for (int32_t x = from; x <= to; x++) {
        fade_dot(c, x, y - 1, 0);
        fade_dot(c, x, y, !((x - (f->reverse ? ia : ib)) & 1));
    }
}

static void fade_wedge(const dk_canvas *c, int32_t a, int32_t b, int rising)
{
    int32_t h = (int32_t)c->height, w = b - a;
    if (w < 2 || b < 2 ||
        a > (int32_t)c->width - 3) /* under three visible columns it reads as a stray mark */
        return;
    for (int32_t i = a < 0 ? -a : 0; i <= w && a + i < (int32_t)c->width; i++) {
        int32_t n = rising ? i : w - i;
        int32_t tall = 1 + (int32_t)(((int64_t)n * (h - 1) + w / 2) / w);
        for (int32_t k = 0; k < tall; k++)
            fade_dot(c, a + i, h - 1 - k, 1);
    }
}

void dk_crossfade_wedges_draw(const dk_canvas *c, const dk_crossfade_view *f)
{
    const dk_frame_window *w = &f->window;
    int32_t ia = fade_column(w, f->in_first), ib = fade_column(w, f->in_end);
    int32_t oa = fade_column(w, f->out_first), ob = fade_column(w, f->out_end);
    if (f->look != 2 || f->in_end <= f->in_first)
        return;
    /* the two wedges never share the marker's column: a clear column stands on it */
    if (f->reverse) {
        fade_wedge(c, ia + 1, ib, 0);
        fade_wedge(c, oa, ob - 1, 1);
    } else {
        fade_wedge(c, ia, ib - 1, 1);
        fade_wedge(c, oa + 1, ob, 0);
    }
}
