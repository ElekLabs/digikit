/* PROTOTYPE (lane/mappings-look, never merged): OPEN LIST. Grouped rows; the chosen row opens up. A caller gives the groups, the cursor and, at times, a note in place of the group title. */
#ifndef DK_LOOK_OPEN_LIST_H
#define DK_LOOK_OPEN_LIST_H
#include <dk/ui/components/scroll_text.h>
#include "key_caps.h"
#include "step_header.h"

typedef struct open_list_row {
    const char *name;
    const char *
        value; /* a short text at the right of the row, top left of the opened row; NULL: keys or nothing */
    const char *hold, *press; /* the same place as key caps */
    const char *corner;       /* top right of the opened row, or NULL */
    const char *state;        /* said in the opened row only; NULL: nothing to say */
    int alert;                /* not 0: "!" before the value in a closed row */
} open_list_row;

typedef struct open_list_group {
    const char *title;
    const open_list_row *row;
    int count;
} open_list_group;

typedef struct open_list {
    const open_list_group *group;
    int groups, at_group, at;
    const char *note; /* in place of the group title, with `note_icon`; NULL: the title */
    const uint16_t *note_icon;
    int step;   /* the step squares of the title row, 0: none */
    int signal; /* a message just came in for the chosen row */
    int only;   /* the groups are the one that the filter keeps: the title says so */
    const dk_scroll_text *scroll; /* of the chosen row's name; NULL: at its start */
} open_list;

static int open_list_value(const dk_canvas *c, int x, int y, const open_list_row *r, int draw)
{
    if (r->value) {
        if (draw)
            c->text(c, x, y, r->value);
        return mk_w(c, r->value);
    }
    return r->hold ? key_caps_draw(c, x, y, r->hold, r->press, draw) : 0;
}

static int open_list_opened(const dk_canvas *c, const open_list_row *r, int signal,
                            const dk_scroll_text *scroll)
{
    int bottom = r->state ? 40 : 31, width;
    width = open_list_value(c, 4, 10, r, 1);
    if (signal)
        c->fill_rect(c, 4 + width + 4, 11, 4 + width + 6, 13, 1);
    if (r->corner)
        c->text(c, 119 - mk_w(c, r->corner), 10, r->corner);
    {
        dk_sub_canvas name = dk_canvas_sub(c, 4, 14, 115, 15);
        dk_scroll_text_draw_in(&name.canvas, DK_FONT_LARGE, r->name, scroll);
    }
    if (r->state)
        c->text(c, 4, 32, r->state);
    mk_round_invert(c, 1, 8, 121, bottom);
    return bottom + 1;
}

static void open_list_draw(const dk_canvas *c, const open_list *v)
{
    uint32_t total = 0, offset = (uint32_t)v->at;
    int y;
    if (v->note) {
        step_header_draw(c, v->note_icon, v->note, v->step, 0);
    } else {
        step_header_draw(c, 0, v->only ? "ONLY" : v->group[v->at_group].title, v->step, 0);
        if (v->only)
            c->text(c, 2 + mk_w(c, "ONLY") + 5, 1, v->group[v->at_group].title);
    }
    y = open_list_opened(c, &v->group[v->at_group].row[v->at], v->signal, v->scroll) + 3;
    for (int g = v->at_group, i = v->at + 1; y <= 55; i++) {
        if (i >= v->group[g].count) {
            if (++g >= v->groups)
                break;
            /* a heading only where its first row fits under it */
            y += 2;
            if (y + 10 > 55)
                break;
            c->text(c, 2, y, v->group[g].title);
            y += 10;
            i = 0;
        }
        const open_list_row *next = &v->group[g].row[i];
        c->text(c, 4, y, next->name);
        {
            /* a value that does not fit beside the name is left to the opened row */
            int width = open_list_value(c, 0, 0, next, 0);
            if (mk_w(c, next->name) + 6 + width <= 116) {
                open_list_value(c, 121 - width, y, next, 1);
                if (next->alert)
                    c->text(c, 121 - width - 7, y, "!");
            }
        }
        y += 10;
    }
    for (int i = 0; i < v->groups; i++) {
        total += (uint32_t)v->group[i].count;
        if (i < v->at_group)
            offset += (uint32_t)v->group[i].count;
    }
    {
        dk_sub_canvas bar = dk_canvas_sub(c, 125, 8, 3, 54);
        dk_scrollbar_style s = dk_scrollbar_style_stock_narrow();
        s.width = 3;
        dk_scrollbar_draw(&bar.canvas, offset, 4, total, &s);
    }
}

/* LEFT: the filter. The catalogue's side panel with ALL and the groups; beside it the names of the group under its cursor. */
static void open_list_filter_draw(const dk_canvas *c, const char *const *items, uint32_t count,
                                  uint32_t chosen, const open_list_group *group, int at,
                                  const dk_scroll_text *scroll)
{
    dk_side_panel_style style = dk_side_panel_style_stock();
    const char *shown[8];
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 1, shown, count, 0, 0, chosen};
    /* the chosen entry and its heading scroll: the panel cuts, so it gets the text from the scroll's place */
    for (uint32_t i = 0; i < count && i < 8; i++)
        shown[i] = items[i] + (i == chosen ? dk_scroll_text_offset(scroll, items[i]) : 0);
    style.left_w = 69;
    dk_side_panel_draw(c, &left, &style);
    {
        dk_sub_canvas title = dk_canvas_sub(c, 74, 1, 54, 7);
        dk_scroll_text_draw_in(&title.canvas, DK_FONT_SMALL, group->title, scroll);
    }
    for (int i = 0, y = 12; i < group->count && y <= 55; i++, y += 10) {
        dk_sub_canvas name = dk_canvas_sub(c, 74, y, 54, 7);
        if (i == at)
            dk_scroll_text_draw_in(&name.canvas, DK_FONT_SMALL, group->row[i].name, scroll);
        else
            name.canvas.text(&name.canvas, 0, 0, group->row[i].name);
    }
}

/* the one hint of a list, after a moment without input */
static void open_list_hint(const dk_canvas *c, const char *word)
{
    c->fill_rect(c, 0, 43, 122, 63, 0);
    mk_arrow(c, 47, 52);
    c->text(c, 55, 52, word);
}

#endif
