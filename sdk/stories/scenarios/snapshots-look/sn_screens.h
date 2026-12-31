/* PROTOTYPE (lane/snapshots-look, never merged): the screens of SNAPSHOTS, drawn with the shared components only. Design: docs/design/snapshots.md. */
#ifndef DK_LOOK_SN_SCREENS_H
#define DK_LOOK_SN_SCREENS_H
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/components/side_panel.h>
#include <dk/ui/components/track_grid.h>
#include <dk/ui/components/value_bar.h>
#include <dk/ui/ui.h>
#include <dk/design/screen_icons.h>

#include "../stock_page.h"

#define SN_COUNT(a) (sizeof(a) / sizeof((a)[0]))

/* ---- look A: the 16 snapshots as the 16 TRIG keys ---- */

/* `used`: a bit for each snapshot with knobs; `on`, `a`, `b`, `cursor`: a number 1 to 16, or 0 for none */
typedef struct sn_grid {
    unsigned used;
    int on, a, b, cursor;
    const char *line;
} sn_grid;

static void sn_grid_draw(const dk_canvas *c, const sn_grid *g)
{
    static char number[16][4];
    dk_track_cell cells[16];
    dk_track_grid screen = {"SNAPSHOTS", g->line, cells, 16, 0, 0, 0, 0};
    for (int k = 0; k < 16; k++) {
        const int used = (g->used >> k) & 1;
        dk_track_cell_number((uint32_t)k, number[k]);
        cells[k].label = k + 1 == g->a ? "A" : k + 1 == g->b ? "B" : number[k];
        cells[k].mark = 0;
        cells[k].state = k + 1 == g->on ? DK_TRACK_CELL_ON
                         : used         ? DK_TRACK_CELL_OFF
                                        : DK_TRACK_CELL_EMPTY;
    }
    dk_track_grid_draw(c, &screen, 0);
    for (int k = 0; k < 16; k++) {
        const int32_t x = DK_TRACK_GRID_X + (k % 8) * DK_TRACK_GRID_PITCH_X;
        const int32_t y = DK_TRACK_GRID_Y + (k / 8) * DK_TRACK_GRID_PITCH_Y;
        /* the number also in an empty place: the grid draws no label there */
        if (cells[k].state == DK_TRACK_CELL_EMPTY)
            c->text(c, x + (DK_TRACK_GRID_CELL_W - c->text_width(c, number[k])) / 2,
                    y + DK_TRACK_CELL_TEXT_Y, number[k]);
        if (k + 1 == g->cursor) {
            c->frame_rect(c, x - 2, y - 2, x + DK_TRACK_GRID_CELL_W + 1,
                          y + DK_TRACK_GRID_CELL_H + 1, 1);
        }
    }
}

/* ---- look B: the 16 snapshots as a detail list ---- */

static void sn_list_draw(const dk_canvas *c, uint32_t cursor)
{
    static const char *const names[16] = {
        "SNAPSHOT 1",  "SNAPSHOT 2",  "SNAPSHOT 3",  "SNAPSHOT 4",  "SNAPSHOT 5",  "SNAPSHOT 6",
        "SNAPSHOT 7",  "SNAPSHOT 8",  "SNAPSHOT 9",  "SNAPSHOT 10", "SNAPSHOT 11", "SNAPSHOT 12",
        "SNAPSHOT 13", "SNAPSHOT 14", "SNAPSHOT 15", "SNAPSHOT 16"};
    static const char *const counts[16] = {"5 KNOBS", "4 KNOBS", "6 KNOBS", "EMPTY", "2 KNOBS"};
    static const char *const states[16] = {"A", "B", "ON"};
    dk_detail_list_item items[16] = {0};
    for (int k = 0; k < 16; k++) {
        items[k].name = names[k];
        items[k].value = counts[k] ? counts[k] : "EMPTY";
        items[k].state = items[k].value;
        items[k].right = states[k];
        items[k].keys = (dk_key_combo){DK_KEY_YES, (uint16_t)(DK_KEY_TRIG(1) + k), 1};
    }
    dk_detail_list_view v = {0};
    v.items = items;
    v.count = 16;
    v.cursor = cursor;
    v.group = "SNAPSHOTS";
    v.device = dk_story_device();
    dk_detail_list_draw(c, &v);
}

/* ---- one snapshot: its knobs ---- */

static const dk_detail_list_item sn_knobs[] = {
    {"TRACK 1", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"FILTER FREQ", "36", {0, 0, 0}, "TRACK 1", "36", 0, 0, 0},
    {"FILTER RESO", "90", {0, 0, 0}, "TRACK 1", "90", 0, 0, 0},
    {"DELAY SEND", "110", {0, 0, 0}, "TRACK 1", "110", 0, 0, 0},
    {"TRACK 2", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"AMP DECAY", "127", {0, 0, 0}, "TRACK 2", "127", 0, 0, 0},
    {"TRACK 5", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"GRAIN SPRAY AMT", "64", {0, 0, 0}, "TRACK 5", "64", 0, 0, 0},
    {"LFO1 DEPTH", "-24", {0, 0, 0}, "TRACK 5", "-24", 0, 0, 0},
};
static const dk_detail_list_item sn_knobs_gone[] = {
    {"TRACK 5", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"GRAIN SPRAY AMT", "64", {0, 0, 0}, "TRACK 5", "64", "MODULE NOT LOADED", 1, 0},
    {"LFO1 DEPTH", "-24", {0, 0, 0}, "TRACK 5", "-24", 0, 0, 0},
};

static void sn_knobs_draw(const dk_canvas *c, const dk_detail_list_item *items, uint32_t count,
                          uint32_t cursor, const char *group)
{
    dk_detail_list_view v = {0};
    v.items = items;
    v.count = count;
    v.cursor = cursor;
    v.group = group;
    v.device = dk_story_device();
    for (uint32_t i = 0; i < count; i++) {
        if (items[i].header)
            continue;
        v.item_position += i < cursor;
        v.item_count++;
    }
    dk_detail_list_draw(c, &v);
}

/* ---- the panels ---- */

static void sn_panel(const dk_canvas *c, dk_panel_side side, const char *const *items,
                     uint32_t count, uint32_t selected)
{
    const dk_side_panel_view view = {side, 1, items, count, 0, 0, selected};
    dk_side_panel_draw(c, &view, 0);
}

/* ---- the header over a page of the firmware (EDIT, and the note of a key press) ---- */

static void sn_header(const dk_canvas *c, const dk_glyph *icon, const char *words,
                      const char *trailing)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const int32_t w = trailing ? c->text_width(c, trailing) : 0;
    dk_sub_canvas box = dk_title_bar_plain_draw(c, icon, words, w, &style);
    if (trailing)
        box.canvas.text(&box.canvas, 0, 0, trailing);
}

static void sn_over_page(const dk_canvas *c, int32_t touched, const dk_glyph *icon,
                         const char *words, const char *trailing)
{
    stock_page_draw(c, &stock_filter_page, touched);
    sn_header(c, icon, words, trailing);
}

/* ---- MORPH ---- */

static void sn_centred(const dk_canvas *c, int32_t y, const char *s)
{
    c->text(c, (128 - c->text_width(c, s)) / 2, y, s);
}

static void sn_right(const dk_canvas *c, int32_t y, const char *s)
{
    c->text(c, 124 - c->text_width(c, s), y, s);
}

/* `value`: 0 to 127, or -1 while MORPH is off */
static void sn_morph_draw(const dk_canvas *c, int value, const char *number, const char *hint,
                          int have_ab)
{
    dk_sub_canvas strip = dk_canvas_sub(c, 0, 0, 128, DK_STRIP_TITLE_H);
    dk_sub_canvas bar = dk_canvas_sub(c, 4, 28, 120, 11);
    c->fill_rect(c, 0, 0, 127, 63, 0);
    dk_title_bar_draw(&strip.canvas, "MORPH", 0);
    c->text(c, 4, 11, have_ab ? "A: 1" : "A: -");
    c->text(c, 4, 19, have_ab ? "5 KNOBS" : "");
    sn_right(c, 11, have_ab ? "B: 2" : "B: -");
    sn_right(c, 19, have_ab ? "4 KNOBS" : "");
    dk_value_bar_draw(&bar.canvas, value < 0 ? 0 : (uint32_t)value, 127, 0);
    sn_centred(c, 43, number);
    sn_centred(c, 56, hint);
}

#endif
