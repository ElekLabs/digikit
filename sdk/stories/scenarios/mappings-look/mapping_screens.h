/* PROTOTYPE (lane/mappings-look, never merged): what only MIDI mappings draws: one mapping (the dial) and the empty list. */
#ifndef DK_LOOK_MAPPING_SCREENS_H
#define DK_LOOK_MAPPING_SCREENS_H
#include "base.h"

/* ---- the knob with its mapped range: the stock sweep, dotted outside the range, three pixels thick inside it, the needle at the value ---- */
/* sine of 0..90 degrees in steps of 6, times 1024 */
static const int16_t mk_sine[16] = {0,   107, 213, 316, 416, 512,  602,  685,
                                    761, 828, 887, 935, 974, 1002, 1018, 1024};

static int mk_sin(int degrees)
{
    int sign = 1, at, rest;
    degrees %= 360;
    if (degrees >= 180) {
        degrees -= 180;
        sign = -1;
    }
    if (degrees > 90)
        degrees = 180 - degrees;
    at = degrees / 6;
    rest = degrees % 6;
    return sign * (mk_sine[at] + (rest ? (mk_sine[at + 1] - mk_sine[at]) * rest / 6 : 0));
}

static void mk_point(const dk_canvas *c, int cx, int cy, int r, int degrees)
{
    int x = cx + ((r * mk_sin(degrees + 90) + 512) >> 10),
        y = cy + ((r * mk_sin(degrees) + 512) >> 10);
    c->fill_rect(c, x, y, x, y, 1);
}

static void mk_dial(const dk_canvas *c, int cx, int cy, int r, int value, int from, int to)
{
    int lo = from < to ? from : to, hi = from < to ? to : from;
    for (int v = 0; v <= 127; v++) {
        int degrees = 135 + 270 * v / 127;
        if (v >= lo && v <= hi)
            for (int t = 0; t < 3; t++)
                mk_point(c, cx, cy, r - t, degrees);
        else if (v % 5 == 0)
            mk_point(c, cx, cy, r, degrees);
    }
    for (int t = 0; t < r - 3; t++)
        mk_point(c, cx, cy, t, 135 + 270 * value / 127);
}

/* ---- one mapping ---- */
static void md_cell(const dk_canvas *c, int cx, int half, const char *label, const char *value,
                    int turned)
{
    mk_center(c, cx, 45, label);
    mk_center(c, cx, 54, value);
    if (turned)
        mk_round_invert(c, cx - half, 43, cx + half, 61);
}

typedef struct md_one {
    const char *title, *source, *from, *to, *channel,
        *project; /* `project`: EVERY or THIS; `from` NULL: the target is an action */
    int value, low, high;
    int turned; /* the cell that an encoder turns, or -1 */
} md_one;

static void md_dial_page(const dk_canvas *c, const md_one *p)
{
    c->text(c, 2, 1, p->title);
    c->text(c, 122 - mk_w(c, "MENU"), 1, "MENU");
    mk_arrow(c, 124, 0);
    if (p->from) {
        mk_dial(c, 26, 26, 15, p->value, p->low, p->high);
        md_cell(c, 13, 12, "FROM", p->from, p->turned == 0);
        md_cell(c, 39, 12, "TO", p->to, p->turned == 1);
    }
    mk_large_center(c, p->from ? 80 : 64, 15, p->source);
    md_cell(c, p->from ? 65 : 39, 12, "CHAN", p->channel, p->turned == 2);
    md_cell(c, p->from ? 104 : 89, 22, p->project, "PROJECT", p->turned == 3);
}

/* ---- empty ---- */
static void md_controller(const dk_canvas *c, int x, int y)
{
    c->frame_rect(c, x, y, x + 26, y + 14, 1);
    for (int i = 0; i < 4; i++) {
        int at = x + 3 + i * 6;
        c->frame_rect(c, at, y + 3, at + 2, y + 5, 1);
        c->fill_rect(c, at + 1, y + 8, at + 1, y + 11, 1);
        c->fill_rect(c, at, y + 9 + (i & 1), at + 2, y + 9 + (i & 1), 1);
    }
}

static void md_empty(const dk_canvas *c)
{
    mk_dial(c, 39, 17, 11, 90, 30, 100);
    for (int x = 55; x <= 73; x += 3)
        c->fill_rect(c, x, 17, x, 17, 1);
    md_controller(c, 77, 10);
    mk_large_center(c, 64, 30, "NO MAPPINGS");
    mk_arrow(c, 47, 54);
    c->text(c, 55, 54, "LEARN");
}

#endif
