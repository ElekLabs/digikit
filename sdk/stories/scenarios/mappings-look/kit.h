/* PROTOTYPE (lane/mappings-look, never merged): drawing shared by the three mappings concepts. New shapes only; every strip, row, cell and panel is the
   catalogue component. */
#ifndef DK_MAPPINGS_LOOK_KIT_H
#define DK_MAPPINGS_LOOK_KIT_H
#include <math.h>
#include <stdlib.h>
#include <dk/ui/ui.h>
#include "../../script.h"
#include "../../stories.h"

/* ---- small icons, 7 rows high, as text rows ---- */
typedef struct mk_icon {
    const char *row[13];
} mk_icon;

/* a key cap */
static const mk_icon mk_key = {
    {".#####.", "#.....#", "#.###.#", "#.###.#", "#.....#", "#######", ".#####."}};
/* CC: a fader with its cap */
static const mk_icon mk_cc = {
    {"...#...", "...#...", "#######", "#.....#", "#######", "...#...", "...#..."}};
/* NRPN: two faders */
static const mk_icon mk_nrpn = {
    {".#...#.", "###..#.", "###..#.", ".#...#.", ".#..###", ".#..###", ".#...#."}};
/* a note */
static const mk_icon mk_note = {
    {"...##..", "...#.#.", "...#..#", "...#...", ".###...", "####...", ".##...."}};
static const mk_icon mk_tick = {
    {".......", "......#", ".....##", "#...##.", "##.##..", ".###...", "..#...."}};
static const mk_icon mk_warn = {{"....#....", "...###...", "...#.#...", "..##.##..", "..##.##..",
                                 ".#######.", ".###.###.", "#########"}};
/* a module that is not loaded: a broken chip */
static const mk_icon mk_off = {
    {"##...##", "#.....#", "..#.#..", "...#...", "..#.#..", "#.....#", "##...##"}};

/* a controller box, 27 x 15: two knobs over two faders */
static inline void mk_controller(const dk_canvas *c, int x, int y);

static inline void mk_px(const dk_canvas *c, int x, int y, int color)
{
    c->fill_rect(c, x, y, x, y, color);
}

static inline void mk_put(const dk_canvas *c, int x, int y, const mk_icon *icon, int color)
{
    for (int r = 0; r < 13 && icon->row[r]; r++)
        for (int i = 0; icon->row[r][i]; i++)
            if (icon->row[r][i] == '#')
                mk_px(c, x + i, y + r, color);
}

/* ---- text ---- */
static inline int mk_w(const dk_canvas *c, const char *s)
{
    return c->text_width(c, s);
}
static inline void mk_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text(c, cx - mk_w(c, s) / 2, y, s);
}
static inline void mk_right(const dk_canvas *c, int right, int y, const char *s)
{
    c->text(c, right - mk_w(c, s) + 1, y, s);
}
static inline void mk_large_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text_in(c, cx - c->text_width_in(c, DK_FONT_LARGE, s) / 2, y, DK_FONT_LARGE, s);
}

/* a lit box with cut corners and dark text in it; returns its width */
static inline int mk_badge(const dk_canvas *c, int x, int y, const char *s)
{
    int w = mk_w(c, s) + 4;
    c->fill_rect(c, x, y, x + w - 1, y + 6, 0);
    c->text(c, x + 2, y, s);
    c->invert_rect(c, x, y, x + w - 1, y + 6);
    mk_px(c, x, y, 0);
    mk_px(c, x + w - 1, y, 0);
    mk_px(c, x, y + 6, 0);
    mk_px(c, x + w - 1, y + 6, 0);
    return w;
}

/* a key cap, 9 rows: an outline with a thicker lower edge; returns its width */
static inline int mk_cap(const dk_canvas *c, int x, int y, const char *s)
{
    int w = mk_w(c, s) + 6;
    c->fill_rect(c, x + 1, y, x + w - 2, y, 1);
    c->fill_rect(c, x, y + 1, x, y + 7, 1);
    c->fill_rect(c, x + w - 1, y + 1, x + w - 1, y + 7, 1);
    c->fill_rect(c, x + 1, y + 7, x + w - 2, y + 8, 1);
    c->text(c, x + 3, y + 1, s);
    return w;
}

/* a triangle pointer: dir 0 left, 1 right; 4 wide, 7 high */
static inline void mk_arrow(const dk_canvas *c, int x, int y, int dir)
{
    for (int i = 0; i < 4; i++) {
        int col = dir ? x + 3 - i : x + i;
        c->fill_rect(c, col, y + 3 - i, col, y + 3 + i, 1);
    }
}

static inline void mk_hdots(const dk_canvas *c, int x0, int x1, int y, int step)
{
    for (int x = x0; x <= x1; x += step)
        mk_px(c, x, y, 1);
}
static inline void mk_vdots(const dk_canvas *c, int x, int y0, int y1, int step)
{
    for (int y = y0; y <= y1; y += step)
        mk_px(c, x, y, 1);
}
static inline void mk_line(const dk_canvas *c, int x0, int y0, int x1, int y1)
{
    int dx = abs(x1 - x0), sx = x0 < x1 ? 1 : -1, dy = -abs(y1 - y0), sy = y0 < y1 ? 1 : -1,
        err = dx + dy;
    for (;;) {
        mk_px(c, x0, y0, 1);
        if (x0 == x1 && y0 == y1)
            break;
        int e2 = 2 * err;
        if (e2 >= dy) {
            err += dy;
            x0 += sx;
        }
        if (e2 <= dx) {
            err += dx;
            y0 += sy;
        }
    }
}

/* ---- the knob with its mapped range ----
   the stock knob sweep (135 degrees, clockwise through the top, 270 long). The ring is dotted outside the range and `thick` pixels inside it; the pointer
   is at the present value. */
static inline void mk_arc_point(const dk_canvas *c, int cx, int cy, double r, int v)
{
    double a = (135.0 + 270.0 * v / 127.0) * 3.14159265358979 / 180.0;
    mk_px(c, cx + (int)lround(r * cos(a)), cy + (int)lround(r * sin(a)), 1);
}

static inline void mk_dial(const dk_canvas *c, int cx, int cy, int r, int value, int from, int to,
                           int thick)
{
    int lo = from < to ? from : to, hi = from < to ? to : from;
    for (int v = 0; v <= 127; v += r > 12 ? 5 : 11)
        if (v < lo || v > hi)
            mk_arc_point(c, cx, cy, r, v);
    for (int i = 0; i <= 600; i++) {
        int v = i * 127 / 600;
        if (v < lo || v > hi)
            continue;
        for (int t = 0; t < thick; t++)
            mk_arc_point(c, cx, cy, r - t, v);
    }
    double a = (135.0 + 270.0 * value / 127.0) * 3.14159265358979 / 180.0;
    double len = r - thick - 1;
    mk_line(c, cx, cy, cx + (int)lround(len * cos(a)), cy + (int)lround(len * sin(a)));
}

/* a straight meter for the range: a dotted rail 0..127, a solid block from..to, a marker at the value */
static inline void mk_range(const dk_canvas *c, int x, int y, int w, int value, int from, int to)
{
    int a = x + from * (w - 1) / 127, b = x + to * (w - 1) / 127, p = x + value * (w - 1) / 127;
    mk_hdots(c, x, x + w - 1, y + 2, 2);
    c->fill_rect(c, a, y + 1, b, y + 3, 1);
    c->fill_rect(c, p - 1, y, p + 1, y + 4, 0);
    c->fill_rect(c, p, y, p, y + 4, 1);
}

static inline void mk_frame_round(const dk_canvas *c, int x0, int y0, int x1, int y1)
{
    c->fill_rect(c, x0, y0, x1, y1, 0);
    c->fill_rect(c, x0 + 1, y0, x1 - 1, y0, 1);
    c->fill_rect(c, x0 + 1, y1, x1 - 1, y1, 1);
    c->fill_rect(c, x0, y0 + 1, x0, y1 - 1, 1);
    c->fill_rect(c, x1, y0 + 1, x1, y1 - 1, 1);
}

static inline void mk_controller(const dk_canvas *c, int x, int y)
{
    mk_frame_round(c, x, y, x + 26, y + 14);
    for (int i = 0; i < 4; i++) {
        int at = x + 3 + i * 6;
        c->frame_rect(c, at, y + 3, at + 2, y + 5, 1);
        c->fill_rect(c, at + 1, y + 8, at + 1, y + 11, 1);
        c->fill_rect(c, at, y + 9 + (i & 1), at + 2, y + 9 + (i & 1), 1);
    }
}

static inline void mk_title(const dk_canvas *c, const char *text)
{
    dk_title_bar_style s = dk_title_bar_style_stock();
    dk_title_bar_draw(c, text, &s);
}

/* the hint strip with key caps in it: up to three (key, word) pairs, spread over the width. "<" and ">" draw the arrow keys. */
static inline void mk_hints(const dk_canvas *c, const char *k0, const char *w0, const char *k1,
                            const char *w1, const char *k2, const char *w2)
{
    const char *keys[3] = {k0, k1, k2}, *words[3] = {w0, w1, w2};
    int width[3] = {0}, total = 0, n = 0;
    c->fill_rect(c, 0, 55, 127, 63, 0);
    mk_hdots(c, 0, 127, 55, 2);
    for (int i = 0; i < 3 && keys[i]; i++, n++) {
        int key = keys[i][0] == '<' || keys[i][0] == '>' ? 4 : mk_w(c, keys[i]) + 4;
        width[i] = key + 2 + mk_w(c, words[i]);
        total += width[i];
    }
    int gap = n > 1 ? (126 - total) / (n - 1) : 0, x = n > 1 ? 1 : (128 - total) / 2;
    for (int i = 0; i < n; i++) {
        int key;
        if (keys[i][0] == '<' || keys[i][0] == '>') {
            mk_arrow(c, x, 57, keys[i][0] == '>');
            key = 4;
        } else {
            key = mk_badge(c, x, 57, keys[i]);
        }
        c->text(c, x + key + 2, 57, words[i]);
        x += width[i] + gap;
    }
}

/* the stock parameter page of one track, as a picture of ours, its cells on the rows of the machine page canvas (from row 11, as the stories place it):
   the track at the left, eight knobs. `touched` inverts one cell and shows its value. */
static inline void mk_stock_page(const dk_canvas *c, int touched, const char *touched_value)
{
    static const char *const label[8] = {"ATK", "DEC", "SUS", "REL", "FREQ", "RES", "TYPE", "ENV"};
    static const int value[8] = {10, 70, 100, 40, 86, 30, 0, 90};
    c->text_in(c, 2, 20, DK_FONT_LARGE, "T1");
    c->text(c, 2, 40, "FLTR");
    for (int i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 21 + (i % 4) * DK_PARAM_CELL_PITCH, 11 + (i / 4) * DK_PARAM_ROW_PITCH,
                          DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(label[i], 0, value[i], 0, 127);
        cell.selected = (uint32_t)(i == touched);
        cell.value_text = touched_value;
        dk_param_cell_draw(&box.canvas, &cell, dk_story_glyph("widget/knob"), 0);
    }
}

#endif
