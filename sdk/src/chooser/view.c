/* The chooser view (<dk/ui/controls/chooser_view.h>), a composite of the focus and the drawing components. The module owns the state and the flow; this reads both on every call (immediate mode) and
   keeps nothing. A module that draws it links this (with the draws of ../ui/focus/ and the text page); the host stories compile the same file. */
#include "../ui/focus/draws.h"
#include "../ui/scroll_page.h"
#include "../ui/style_load.h"
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/input_event.h>
#include <dk/ui/components/browser_list.h>
#include <dk/ui/components/side_panel.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/controls/chooser_view.h>
#include <dk/ui/layout/inset.h>

enum { TITLE_ROWS = 8 };

static void copy_text(char *to, uint32_t cap, const char *from)
{
    uint32_t i = 0;
    while (from && from[i] && i + 1 < cap) {
        to[i] = from[i];
        i++;
    }
    to[i] = 0;
}

/* A refusal is logged on the device (a warning event with `what` and `value`, as for a style struct); a host build has no log. */
static void refuse(const char *what, uint32_t value)
{
#if __STDC_HOSTED__
    (void)what;
    (void)value;
#else
    DK_UI_STYLE_REFUSED(what, value);
#endif
}

/* The state `v` when `dk_chooser_view_attach_sized` made it for a header at least as big as this runtime's struct; else nothing may be read or written. */
static int32_t view_ok(const dk_chooser_view *v)
{
    return v && v->size >= (uint32_t)sizeof *v;
}

static int32_t level_ok(int32_t level)
{
    return level >= 0 && level < DK_CHOOSER_LEVELS;
}

/* The flow's structs as this code reads them, the one rule of the structs it only reads: a field past the caller's `size` stays zero, so it reads as absent; a `size` below the first
   version is refused. 1 when `out` can be used. */
static int32_t rows_load(const dk_chooser_rows *in, dk_chooser_rows *out)
{
    const dk_chooser_rows none = {0};
    *out = none;
    return in && dk_ui_style_load(out, sizeof *out, in, DK_CHOOSER_ROWS_SIZE_V1, "chooser_rows");
}

static int32_t events_load(const dk_chooser_events *in, dk_chooser_events *out)
{
    const dk_chooser_events none = {0};
    *out = none;
    return in &&
           dk_ui_style_load(out, sizeof *out, in, DK_CHOOSER_EVENTS_SIZE_V1, "chooser_events");
}

static int32_t lines_load(const dk_chooser_lines *in, dk_chooser_lines *out)
{
    const dk_chooser_lines none = {0};
    *out = none;
    return in && dk_ui_style_load(out, sizeof *out, in, DK_CHOOSER_LINES_SIZE_V1, "chooser_lines");
}

/* The row function's argument: the level's rows and the cell the function builds the item from, on the stack of the call that built the view. */
typedef struct row_source {
    dk_chooser_rows rows;
    dk_chooser_cell *cell;
} row_source;

static void row_fn(void *arg, uint32_t index, dk_browser_item *out)
{
    const row_source *src = (const row_source *)arg;
    dk_chooser_cell *cell = src->cell;
    cell->left[0] = cell->name[0] = cell->right[0] = 0;
    if (src->rows.cell)
        src->rows.cell(src->rows.arg, index, cell);
    *out = dk_browser_item_make(cell->left[0] ? cell->left : 0, cell->name,
                                cell->right[0] ? cell->right : 0, 0, 0);
}

/* The rows of `lv` as the list reads them: the count of this moment and the row function. `src` must outlive the call. */
static dk_browser_view rows_of(dk_chooser_view *v, dk_chooser_level *lv, row_source *src)
{
    int32_t ok = rows_load(lv->rows, &src->rows);
    dk_browser_view view =
        dk_browser_view_make(0, ok && src->rows.count ? src->rows.count(src->rows.arg) : 0);
    src->cell = &v->cell;
    view.item = row_fn;
    view.arg = src;
    view.empty = src->rows.empty;
    return view;
}

static void to_list(dk_chooser_view *v, dk_chooser_level *lv)
{
    dk_focus_set(&lv->focus, lv->list);
    v->panel_n = 0;
}

int32_t dk_chooser_view_attach_sized(dk_chooser_view *v, dk_ui_view *view, const char *title,
                                     uint32_t size)
{
    uint8_t *p = (uint8_t *)v;
    if (!v) {
        refuse("chooser_view null", 0);
        return DK_E_MISSING;
    }
    if (size < (uint32_t)sizeof *v) {
        refuse("chooser_view got", size);
        refuse("chooser_view need", (uint32_t)sizeof *v);
        return DK_E_CONTRACT;
    }
    for (uint32_t i = 0; i < size; i++)
        p[i] = 0;
    v->view = view;
    copy_text(v->title, sizeof v->title, title);
    for (int32_t i = 0; i < DK_CHOOSER_LEVELS; i++) {
        dk_chooser_level *lv = &v->lv[i];
        dk_focus_init_sized(&lv->focus, view, (uint32_t)sizeof lv->room);
        lv->list = dk_focus_add_list(&lv->focus);
        lv->panel = dk_focus_add_panel(&lv->focus, 1);
        lv->info = dk_focus_add_scroll(&lv->focus);
        if (lv->list < 0 || lv->panel < 0 || lv->info < 0) {
            refuse("chooser_view focus", (uint32_t)i);
            for (uint32_t k = 0; k < size; k++)
                p[k] = 0; /* nothing half made: v->size is 0 again */
            return DK_E_NOMEM;
        }
    }
    v->size = size;
    return DK_OK;
}

void dk_chooser_view_set_level(dk_chooser_view *v, int32_t level, const dk_chooser_rows *rows,
                               const dk_chooser_events *events)
{
    if (!view_ok(v) || !level_ok(level))
        return;
    dk_chooser_rows r;
    dk_chooser_events ev;
    if ((rows && !rows_load(rows, &r)) || (events && !events_load(events, &ev)))
        return;
    v->lv[level].rows = rows;
    v->lv[level].events = events;
}

void dk_chooser_view_show(dk_chooser_view *v, int32_t level)
{
    if (!view_ok(v) || !level_ok(level))
        return;
    v->shown = level;
    to_list(v, &v->lv[level]);
}

void dk_chooser_view_set_folder(dk_chooser_view *v, const char *text)
{
    if (view_ok(v))
        copy_text(v->folder, sizeof v->folder, text);
}

void dk_chooser_view_select(dk_chooser_view *v, int32_t level, uint32_t row)
{
    if (!view_ok(v) || !level_ok(level))
        return;
    v->lv[level].pending = row;
    v->lv[level].has_pending = 1;
}

uint32_t dk_chooser_view_selected(dk_chooser_view *v, int32_t level)
{
    row_source src;
    dk_browser_view rows;
    dk_chooser_level *lv;
    if (!view_ok(v) || !level_ok(level) || !v->lv[level].rows)
        return 0;
    lv = &v->lv[level];
    rows = rows_of(v, lv, &src);
    return dk_focus_list_selected(&lv->focus, lv->list, &rows);
}

void dk_chooser_view_set_panel(dk_chooser_view *v, const char *const *texts, uint32_t n)
{
    if (!view_ok(v))
        return;
    v->panel_n = 0;
    if (!texts)
        return;
    for (uint32_t i = 0; i < n && i < DK_CHOOSER_PANEL_ROWS; i++) {
        copy_text(v->panel_text[i], sizeof v->panel_text[i], texts[i]);
        v->panel_ptr[i] = v->panel_text[i];
        v->panel_n++;
    }
}

void dk_chooser_view_set_info(dk_chooser_view *v, const dk_chooser_lines *lines)
{
    dk_chooser_level *lv;
    dk_chooser_lines l;
    if (!view_ok(v) || !lines_load(lines, &l))
        return;
    lv = &v->lv[v->shown];
    v->info = lines;
    dk_focus_scroll_to_top(&lv->focus, lv->info);
    dk_focus_set(&lv->focus, lv->info);
}

void dk_chooser_view_draw(dk_chooser_view *v, const dk_canvas *c)
{
    dk_chooser_level *lv;
    dk_sub_canvas title, list;
    row_source src;
    dk_browser_view rows;
    dk_component focused;
    if (!view_ok(v) || !c || !v->lv[v->shown].rows)
        return;
    lv = &v->lv[v->shown];
    if (lv->has_pending) {
        rows = rows_of(v, lv, &src);
        dk_focus_list_select(&lv->focus, lv->list, &rows, lv->pending);
        lv->has_pending = 0;
    }
    focused = dk_focus_focused(&lv->focus);
    title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7);
    list = dk_layout_inset(c, 0, TITLE_ROWS, 0, 0);
    if (focused == lv->info) {
        dk_title_bar_draw(&title.canvas, "INFO", 0);
        dk_chooser_lines l;
        if (lines_load(v->info, &l)) {
            dk_page_lines page = {l.count, l.line, l.arg};
            dk_focus_scroll_page_draw(&list.canvas, &lv->focus, lv->info, &page);
        }
        return;
    }
    rows = rows_of(v, lv, &src);
    if (v->shown == DK_CHOOSER_LEVEL_BROWSER) {
        dk_title_bar_draw(&title.canvas, v->folder, 0);
        dk_focus_list_draw_plain(&list.canvas, &lv->focus, lv->list, &rows, 0);
    } else {
        dk_title_bar_draw(&title.canvas, v->title, 0);
        dk_focus_list_draw(&list.canvas, &lv->focus, lv->list, &rows, 0);
    }
    if (focused == lv->panel)
        dk_focus_panel_draw(&list.canvas, &lv->focus, lv->panel, 1, v->panel_ptr, v->panel_n, 0);
}

/* One key of the list level: the flow's events. */
static void route_list(dk_chooser_view *v, dk_chooser_level *lv, const dk_input_event *e,
                       const dk_route *r)
{
    dk_chooser_events loaded;
    const dk_chooser_events *ev = &loaded;
    row_source src;
    dk_browser_view rows = rows_of(v, lv, &src);
    if (!events_load(lv->events, &loaded))
        return;
    if (r->action == DK_FOCUS_LIST_PICKED && ev->picked)
        ev->picked(ev->arg, (uint32_t)r->arg0);
    else if (r->action == DK_FOCUS_LIST_BACK && ev->back)
        ev->back(ev->arg);
    else if (r->action == DK_FOCUS_LIST_ADJUSTED) {
        if ((e->flags & DK_INPUT_FLAG_FUNC) && v->shown == DK_CHOOSER_LEVEL_BROWSER) {
            if (ev->walk)
                ev->walk(ev->arg, r->arg0 > 0 ? 1 : -1);
        } else if (r->arg0 > 0 && rows.count > 0 && ev->panel_open) {
            uint32_t row = dk_focus_list_selected(&lv->focus, lv->list, &rows);
            v->panel_n = 0;
            ev->panel_open(ev->arg, row);
            if (v->panel_n > 0 && lv == &v->lv[v->shown]) {
                dk_focus_panel_show(&lv->focus, lv->panel, v->panel_n, 0);
                dk_focus_set(&lv->focus, lv->panel);
            }
        }
    }
}

int32_t dk_chooser_view_input(dk_chooser_view *v, const dk_input_event *e)
{
    dk_chooser_level *lv;
    row_source src;
    dk_browser_view rows;
    dk_focus_sources sources;
    dk_route r;
    if (!view_ok(v) || !e)
        return 0;
    lv = &v->lv[v->shown];
    /* the stock sample browser does not scroll by its level knob */
    if (v->shown == DK_CHOOSER_LEVEL_BROWSER && e->kind == DK_INPUT_ENCODER &&
        e->control == DK_INPUT_ENCODER_LEVEL)
        return 1;
    rows = rows_of(v, lv, &src);
    sources = dk_focus_sources_make(0, &rows);
    dk_focus_route(&lv->focus, e, &sources, &r);
    if (!r.handled)
        return 0;
    if (r.kind == DK_COMPONENT_LIST)
        route_list(v, lv, e, &r);
    else if (r.kind == DK_COMPONENT_PANEL) {
        if (r.action == DK_FOCUS_PANEL_LEAVE)
            to_list(v, lv);
        else if (r.action == DK_FOCUS_PANEL_PICKED) {
            uint32_t row = dk_focus_list_selected(&lv->focus, lv->list, &rows);
            dk_chooser_events ev;
            to_list(v, lv);
            if (events_load(lv->events, &ev) && ev.action)
                ev.action(ev.arg, row, (uint32_t)r.arg0);
        }
    } else if (r.kind == DK_COMPONENT_SCROLL && r.action == DK_FOCUS_SCROLL_BACK)
        dk_focus_set(&lv->focus, lv->list);
    return 1;
}
