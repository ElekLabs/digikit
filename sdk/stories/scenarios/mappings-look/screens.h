/* PROTOTYPE (lane/mappings-look, never merged): the drawing of the mappings screens, as the reference for the build. What a module would draw itself; the
   opened row, the side panel and the scroll bar are catalogue components. Integers only, so the sizes compiled for the device mean something. */
#ifndef DK_MAPPINGS_LOOK_SCREENS_H
#define DK_MAPPINGS_LOOK_SCREENS_H
#include <dk/ui/ui.h>

/* ---- small pictures: one uint16 for each row, bit 15 the left column ---- */
static const uint16_t mk_cc[7] = {0x1000, 0x1000, 0xfe00, 0x8200, 0xfe00, 0x1000, 0x1000};
static const uint16_t mk_turn[7] = {0x7400, 0x8c00, 0x9c00, 0x9000, 0x8200, 0x4400, 0x3800};
static const uint16_t mk_tick[7] = {0x0000, 0x0200, 0x0600, 0x8c00, 0xd800, 0x7000, 0x2000};
static const uint16_t mk_warn[8] = {0x0800, 0x1c00, 0x1400, 0x3600, 0x3600, 0x7f00, 0x7700, 0xff80};

static void mk_put(const dk_canvas *c, int x, int y, const uint16_t *rows, int n)
{
    for (int r = 0; r < n; r++)
        for (int i = 0; i < 9; i++)
            if (rows[r] & (0x8000u >> i))
                c->fill_rect(c, x + i, y + r, x + i, y + r, 1);
}

static int mk_w(const dk_canvas *c, const char *s)
{
    return c->text_width(c, s);
}
static void mk_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text(c, cx - mk_w(c, s) / 2, y, s);
}
static void mk_large_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text_in(c, cx - c->text_width_in(c, DK_FONT_LARGE, s) / 2, y, DK_FONT_LARGE, s);
}

/* a triangle that points right; 4 wide, 7 high */
static void mk_arrow(const dk_canvas *c, int x, int y)
{
    for (int i = 0; i < 4; i++)
        c->fill_rect(c, x + i, y + i, x + i, y + 6 - i, 1);
}

static void mk_round_invert(const dk_canvas *c, int x0, int y0, int x1, int y1)
{
    c->invert_rect(c, x0, y0, x1, y1);
    c->invert_rect(c, x0, y0, x0, y0);
    c->invert_rect(c, x1, y0, x1, y0);
    c->invert_rect(c, x0, y1, x0, y1);
    c->invert_rect(c, x1, y1, x1, y1);
}

/* a key cap, 9 rows from y: an outline with a thicker lower edge; returns its width */
static int mk_cap(const dk_canvas *c, int x, int y, const char *s)
{
    int w = mk_w(c, s) + 6;
    c->fill_rect(c, x + 1, y, x + w - 2, y, 1);
    c->fill_rect(c, x, y + 1, x, y + 7, 1);
    c->fill_rect(c, x + w - 1, y + 1, x + w - 1, y + 7, 1);
    c->fill_rect(c, x + 1, y + 7, x + w - 2, y + 8, 1);
    c->text(c, x + 3, y + 1, s);
    return w;
}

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

/* ---- the list ---- */
typedef struct md_map {
    const char *name;
    const char *source; /* NULL: a key chord, `hold` + `press` */
    const char *hold, *press;
    const char *channel; /* "CHAN n", or NULL */
    const char *state;   /* said in the opened row only; NULL: nothing to say */
} md_map;

typedef struct md_group {
    const char *title;
    const md_map *map;
    int count;
} md_group;

static int md_source_width(const dk_canvas *c, const md_map *m)
{
    return m->source ? mk_w(c, m->source) : mk_w(c, m->hold) + mk_w(c, m->press) + 6 + 6 + 7;
}

/* the source with its text at row y; key chords are key caps */
static void md_source(const dk_canvas *c, int x, int y, const md_map *m)
{
    if (m->source) {
        c->text(c, x, y, m->source);
    } else {
        x += mk_cap(c, x, y - 1, m->hold);
        c->text(c, x + 1, y, "+");
        mk_cap(c, x + 7, y - 1, m->press);
    }
}

/* the opened row: the catalogue's selection block (source and channel on top, the name large) and, for a state, one line under the name */
static int md_block(const dk_canvas *c, const md_map *m)
{
    dk_selection_block_style style = dk_selection_block_style_stock();
    int height = m->state ? 33 : 24;
    dk_sub_canvas box = dk_canvas_sub(c, 1, 8, 121, height);
    style.text_x = 3;
    style.top_y = 2;
    style.name_y = 6;
    dk_selection_block_draw(&box.canvas, m->source, m->channel, m->name, 0, &style);
    if (!m->source || m->state) {
        /* what the block does not take is drawn lit on dark, then turned back */
        c->invert_rect(c, 1, 8, 121, 8 + height - 1);
        if (!m->source)
            md_source(c, 4, 10, m);
        if (m->state)
            c->text(c, 4, 32, m->state);
        c->invert_rect(c, 1, 8, 121, 8 + height - 1);
    }
    c->invert_rect(c, 1, 8, 1, 8);
    c->invert_rect(c, 121, 8, 121, 8);
    c->invert_rect(c, 1, 8 + height - 1, 1, 8 + height - 1);
    c->invert_rect(c, 121, 8 + height - 1, 121, 8 + height - 1);
    return 8 + height;
}

/* the group of the chosen mapping, the opened row, what comes next */
static void md_list(const dk_canvas *c, const md_group *group, int groups, int g, int at)
{
    uint32_t total = 0, offset = (uint32_t)at;
    int y;
    c->text(c, 2, 1, group[g].title);
    y = md_block(c, &group[g].map[at]) + 3;
    for (int gi = g, i = at + 1; y <= 55; i++) {
        if (i >= group[gi].count) {
            if (++gi >= groups)
                break;
            /* a heading only where its first row fits under it */
            y += 2;
            if (y + 10 > 55)
                break;
            c->text(c, 2, y, group[gi].title);
            y += 10;
            i = 0;
        }
        const md_map *next = &group[gi].map[i];
        c->text(c, 4, y, next->name);
        /* a source that does not fit beside the name is left to the opened row */
        if (mk_w(c, next->name) + 6 + md_source_width(c, next) <= 116)
            md_source(c, 121 - md_source_width(c, next), y, next);
        y += 10;
    }
    for (int i = 0; i < groups; i++) {
        total += (uint32_t)group[i].count;
        if (i < g)
            offset += (uint32_t)group[i].count;
    }
    {
        dk_sub_canvas bar = dk_canvas_sub(c, 125, 8, 3, 54);
        dk_scrollbar_style s = dk_scrollbar_style_stock_narrow();
        s.width = 3;
        dk_scrollbar_draw(&bar.canvas, offset, 4, total, &s);
    }
}

/* the one hint of the list, after a moment without input */
static void md_learn_hint(const dk_canvas *c)
{
    c->fill_rect(c, 0, 43, 122, 63, 0);
    mk_arrow(c, 47, 52);
    c->text(c, 55, 52, "LEARN");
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
    const char *title, *source, *from, *to, *channel, *saved_in;
    int value, low, high;
    int turned; /* the cell that an encoder turns, or -1 */
} md_one;

static void md_dial_page(const dk_canvas *c, const md_one *p)
{
    c->text(c, 2, 1, p->title);
    c->text(c, 122 - mk_w(c, "MENU"), 1, "MENU");
    mk_arrow(c, 124, 0);
    mk_dial(c, 26, 26, 15, p->value, p->low, p->high);
    mk_large_center(c, 80, 15, p->source);
    md_cell(c, 13, 12, "FROM", p->from, p->turned == 0);
    md_cell(c, 39, 12, "TO", p->to, p->turned == 1);
    md_cell(c, 65, 12, "CHAN", p->channel, p->turned == 2);
    md_cell(c, 104, 22, "SAVED IN", p->saved_in, p->turned == 3);
}

/* ---- learn: the words take the header rows of the stock page (0..9), so no knob is covered ---- */
static void md_learn(const dk_canvas *c, const uint16_t *icon, const char *words, int step)
{
    c->fill_rect(c, 0, 0, 127, 10, 0);
    if (icon)
        mk_put(c, 2, 1, icon, 7);
    c->text(c, icon ? 13 : 2, 2, words);
    for (int i = 0; step && i < 3; i++) {
        int x = 111 + i * 6;
        if (i < step)
            c->fill_rect(c, x, 3, x + 3, 6, 1);
        else
            c->frame_rect(c, x, 3, x + 3, 6, 1);
    }
    for (int x = 0; x < 128; x += 3)
        c->fill_rect(c, x, 10, x, 10, 1);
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
