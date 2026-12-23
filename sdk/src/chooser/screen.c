/* The chooser screen (screen.h): one view, a focus for each level, drawn by the components of <dk/ui/ui.h>. It decides no pixel itself and no key's meaning: a level's rows and events are the flow's, the cursor,
   the window, the panel and the INFO scroll are the focus's (dk_focus_*), the drawing is the package's (dk_focus_list_draw, dk_focus_list_draw_plain, dk_side_panel_draw, dk_column_row_draw). */
#include <stddef.h>
#include "screen.h"
#include <dk/core/status.h>
#include <dk/platform/input_event.h>
#include <dk/ui/ui.h>

enum { TITLE_ROWS = 8, TITLE_TEXT = 32, FOLDER_TEXT = 40 };

/* The room of one focus. The state is the Rust `Focus`, which is larger on a 64-bit host than on the device (focus.h): a host build (the stories) gives it more room. */
#if __STDC_HOSTED__
enum { FOCUS_ROOM = 1024 };
#else
enum { FOCUS_ROOM = sizeof(dk_focus) };
#endif

typedef struct level {
    union {
        dk_focus focus;
        uint8_t room[FOCUS_ROOM];
    };
    dk_component list, panel, info;
    const dk_chooser_rows *rows;
    const dk_chooser_events *events;
    uint32_t pending; /* the row `select` asked for, applied at the next draw */
    int32_t has_pending;
} level;

static struct {
    dk_ui *ui;
    dk_ui_view *view;
    int32_t shown;   /* the level on screen */
    int32_t closing; /* `close` is running: the view's closed call is ours */
    char title[TITLE_TEXT];
    char folder[FOLDER_TEXT];
    level lv[DK_CHOOSER_LEVELS];
    dk_chooser_cell
        cell; /* the row the row function builds: the item points into it until the next call */
    char panel_text[DK_CHOOSER_PANEL_ROWS][DK_CHOOSER_PANEL_TEXT];
    const char *panel_ptr[DK_CHOOSER_PANEL_ROWS];
    uint32_t panel_n;
    char info_text[DK_CHOOSER_INFO_TEXT]; /* the lines, each ended by '\n' */
} S;

static void copy_text(char *to, uint32_t cap, const char *from)
{
    uint32_t i = 0;
    while (from && from[i] && i + 1 < cap) {
        to[i] = from[i];
        i++;
    }
    to[i] = 0;
}

/* ---- rows: the flow's source as the list's row function ---- */

static void row_item(void *arg, uint32_t index, dk_browser_item *out)
{
    const level *lv = (const level *)arg;
    dk_chooser_cell *cell = &S.cell;
    cell->left[0] = cell->name[0] = cell->right[0] = 0;
    cell->current = 0;
    lv->rows->cells(lv->rows->arg, index, 1, cell);
    *out = dk_browser_item_make(cell->left[0] ? cell->left : 0, cell->name,
                                cell->right[0] ? cell->right : 0, 0, 0);
}

/* The rows of `lv` as the list reads them: the count of this moment and the row function. */
static dk_browser_view rows_of(level *lv)
{
    dk_browser_view v = dk_browser_view_make(0, lv->rows ? lv->rows->count(lv->rows->arg) : 0);
    v.item = row_item;
    v.arg = lv;
    v.empty = lv->rows ? lv->rows->empty : 0;
    return v;
}

static int32_t level_ok(int32_t level_id)
{
    return level_id >= 0 && level_id < DK_CHOOSER_LEVELS;
}

/* ---- the view ---- */

static void apply_pending(level *lv)
{
    if (lv->has_pending && lv->rows) {
        dk_browser_view rows = rows_of(lv);
        dk_focus_list_select(&lv->focus, lv->list, &rows, lv->pending);
    }
    lv->has_pending = 0;
}

static void draw_info(const dk_canvas *c, level *lv)
{
    dk_sub_canvas title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7),
                  box = dk_layout_inset(c, 0, TITLE_ROWS, 0, 0);
    dk_title_bar_draw(&title.canvas, "INFO", 0);
    dk_focus_scroll_page_draw(&box.canvas, &lv->focus, lv->info, S.info_text);
}

static void draw(void *arg, const dk_canvas *c)
{
    level *lv = &S.lv[S.shown];
    dk_sub_canvas title, list;
    dk_browser_view rows;
    dk_component focused;
    (void)arg;
    if (!lv->rows)
        return;
    apply_pending(lv);
    focused = dk_focus_focused(&lv->focus);
    if (focused == lv->info) {
        draw_info(c, lv);
        return;
    }
    title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7);
    list = dk_layout_inset(c, 0, TITLE_ROWS, 0, 0);
    rows = rows_of(lv);
    if (S.shown == DK_CHOOSER_LEVEL_BROWSER) {
        dk_title_bar_draw(&title.canvas, S.folder, 0);
        dk_focus_list_draw_plain(&list.canvas, &lv->focus, lv->list, &rows, 0);
    } else {
        dk_title_bar_draw(&title.canvas, S.title, 0);
        dk_focus_list_draw(&list.canvas, &lv->focus, lv->list, &rows, 0);
    }
    if (focused == lv->panel) {
        dk_focus_panel_draw(&list.canvas, &lv->focus, lv->panel, DK_PANEL_SIDE_RIGHT, S.panel_ptr,
                            S.panel_n, 0);
    }
}

static void to_list(level *lv)
{
    dk_focus_set(&lv->focus, lv->list);
    S.panel_n = 0;
}

/* One key of the list level: the flow's events. Returns 1 when the key was used. */
static int32_t route_list(level *lv, const dk_input_event *e, const dk_route *r)
{
    const dk_chooser_events *ev = lv->events;
    dk_browser_view rows = rows_of(lv);
    uint32_t row = dk_focus_list_selected(&lv->focus, lv->list, &rows);
    if (!ev)
        return 1;
    if (r->action == DK_FOCUS_LIST_PICKED && ev->picked)
        ev->picked(ev->arg, (uint32_t)r->arg0);
    else if (r->action == DK_FOCUS_LIST_BACK && ev->back)
        ev->back(ev->arg);
    else if (r->action == DK_FOCUS_LIST_ADJUSTED) {
        if ((e->flags & DK_INPUT_FLAG_FUNC) && S.shown == DK_CHOOSER_LEVEL_BROWSER) {
            if (ev->walk)
                ev->walk(ev->arg, r->arg0 > 0 ? 1 : -1);
        } else if (r->arg0 > 0 && rows.count > 0 && ev->panel_open) {
            S.panel_n = 0;
            ev->panel_open(ev->arg, row);
            if (S.panel_n > 0 && lv == &S.lv[S.shown]) {
                dk_focus_panel_show(&lv->focus, lv->panel, S.panel_n, 0);
                dk_focus_set(&lv->focus, lv->panel);
            }
        }
    }
    return 1;
}

static int32_t input(void *arg, const dk_input_event *e)
{
    level *lv = &S.lv[S.shown];
    dk_browser_view rows = rows_of(lv);
    dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route r;
    (void)arg;
    /* the stock sample browser does not scroll by its level knob */
    if (S.shown == DK_CHOOSER_LEVEL_BROWSER && e->kind == DK_INPUT_ENCODER &&
        e->control == DK_INPUT_ENCODER_LEVEL)
        return 1;
    dk_focus_route(&lv->focus, e, &sources, &r);
    if (!r.handled)
        return 0;
    if (r.kind == DK_COMPONENT_LIST)
        return route_list(lv, e, &r);
    if (r.kind == DK_COMPONENT_PANEL) {
        if (r.action == DK_FOCUS_PANEL_LEAVE)
            to_list(lv);
        else if (r.action == DK_FOCUS_PANEL_PICKED) {
            uint32_t row = dk_focus_list_selected(&lv->focus, lv->list, &rows);
            to_list(lv);
            if (lv->events && lv->events->action)
                lv->events->action(lv->events->arg, row, (uint32_t)r.arg0);
        }
    } else if (r.kind == DK_COMPONENT_SCROLL && r.action == DK_FOCUS_SCROLL_BACK)
        dk_focus_set(&lv->focus, lv->list);
    return 1;
}

static void closed(void *arg)
{
    const dk_chooser_events *ev = S.lv[S.shown].events;
    (void)arg;
    S.view = 0;
    if (!S.closing && ev && ev->closed)
        ev->closed(ev->arg);
}

static const dk_ui_view_desc view_desc = {
    sizeof(dk_ui_view_desc), "sdk.chooser", 0, draw, input, closed, 0, 0, 0};

/* ---- the verbs ---- */

int32_t dk_chooser_screen_open(dk_ui *ui, const char *title)
{
    if (!ui)
        return DK_E_MISSING;
    copy_text(S.title, sizeof S.title, title);
    if (S.view && dk_chooser_screen_is_open())
        return DK_OK;
    S.ui = ui;
    S.view = dk_ui_view_open(ui, &view_desc);
    if (!S.view)
        return DK_E_NOMEM;
    for (int32_t i = 0; i < DK_CHOOSER_LEVELS; i++) {
        level *lv = &S.lv[i];
        dk_focus_init_sized(&lv->focus, S.view, (uint32_t)sizeof lv->room);
        lv->list = dk_focus_add_list(&lv->focus);
        lv->panel = dk_focus_add_panel(&lv->focus, 1);
        lv->info = dk_focus_add_scroll(&lv->focus);
        lv->rows = 0;
        lv->events = 0;
        lv->has_pending = 0;
    }
    S.shown = DK_CHOOSER_LEVEL_SLOTS;
    S.panel_n = 0;
    S.folder[0] = 0;
    return DK_OK;
}

void dk_chooser_screen_close(void)
{
    if (!S.view)
        return;
    S.closing = 1;
    dk_ui_view_close(S.view);
    S.closing = 0;
    S.view = 0;
}

int32_t dk_chooser_screen_is_open(void)
{
    return S.view != 0;
}

void dk_chooser_screen_set_level(int32_t level_id, const dk_chooser_rows *rows,
                                 const dk_chooser_events *events)
{
    if (!level_ok(level_id))
        return;
    S.lv[level_id].rows = rows;
    S.lv[level_id].events = events;
}

void dk_chooser_screen_show(int32_t level_id)
{
    level *lv;
    if (!level_ok(level_id))
        return;
    S.shown = level_id;
    lv = &S.lv[level_id];
    S.panel_n = 0;
    to_list(lv);
}

void dk_chooser_screen_set_folder(const char *text)
{
    copy_text(S.folder, sizeof S.folder, text);
}

void dk_chooser_screen_select(int32_t level_id, uint32_t row)
{
    if (!level_ok(level_id))
        return;
    S.lv[level_id].pending = row;
    S.lv[level_id].has_pending = 1;
}

uint32_t dk_chooser_screen_selected(int32_t level_id)
{
    level *lv;
    dk_browser_view rows;
    if (!level_ok(level_id) || !S.view || !S.lv[level_id].rows)
        return 0;
    lv = &S.lv[level_id];
    rows = rows_of(lv);
    return dk_focus_list_selected(&lv->focus, lv->list, &rows);
}

void dk_chooser_screen_set_panel(const char *const *texts, uint32_t n)
{
    S.panel_n = 0;
    if (!texts)
        return;
    for (uint32_t i = 0; i < n && i < DK_CHOOSER_PANEL_ROWS; i++) {
        copy_text(S.panel_text[i], sizeof S.panel_text[i], texts[i]);
        S.panel_ptr[i] = S.panel_text[i];
        S.panel_n++;
    }
}

void dk_chooser_screen_set_info(const char *const *lines, uint32_t n)
{
    uint32_t used = 0;
    level *lv = &S.lv[S.shown];
    if (!S.view || !lines)
        return;
    for (uint32_t i = 0; i < n; i++) {
        for (const char *s = lines[i]; s && *s && used + 2 < sizeof S.info_text; s++)
            S.info_text[used++] = *s;
        if (used + 2 < sizeof S.info_text)
            S.info_text[used++] = '\n'; /* a line ends with '\n' */
    }
    S.info_text[used] = 0;
    dk_focus_scroll_to_top(&lv->focus, lv->info);
    dk_focus_set(&lv->focus, lv->info);
}
