/* The MODULES browser view (browser_view.h). One view at a time: `g_slot` points at the arena block that holds the view's whole state, or is NULL. */
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk/shared/module_words.h>
#include <dk/ui/ui.h>
#include "dkrt.h"
#include "browser_view.h"
#include "menu_view.h"
#include "browser_screen.h"
#include "rows_screen.h"

#define VIEW_ID "modules" /* the view's identity for this module (dk_ui_view_desc.id) */
#define NAME_BYTES 64     /* a module name: a store path holds 63 characters at most */
#define PANEL_MAX 16 /* the rows of a panel page the view draws (the model's pages are 8 at most) */
#define PANEL_TEXT DK_CANVAS_TEXT_MAX /* a panel row's text, as the side panel cuts it */
#define BAR_TEXT 128 /* the bar's text: the notices, the kinds in the filter and `+n HIDDEN` */

typedef struct browser_state {
    menu_view view;
    browser_source src;
    dkm_browser *model;
    dk_scroll_text scroll;
    dk_scroll_text bar_scroll; /* the filter bar's text, when it is wider than its room */
    /* what the model says about the left panel and the bar, read again for each frame */
    char panel_text[PANEL_MAX][PANEL_TEXT];
    const char *panel_item[PANEL_MAX];
    uint8_t panel_check[PANEL_MAX];
    char bar[BAR_TEXT];
    uint32_t info_entry; /* the entry the INFO page is about */
    /* the rows: one array each, `room` long, carved from one block (`rows`), of which `count` are in use */
    uint8_t *rows;
    uint32_t room, count;
    dkm_entry *entries;
    dk_browser_item *items; /* in row order: what the list draws */
    char *names; /* NAME_BYTES each, in entry order: the upper_ascii-case text the items point at */
    uint8_t *checked; /* in entry order */
} browser_state;

static menu_view *g_slot; /* the open view's state, which starts with its menu_view */

static browser_state *open_view(void)
{
    return (browser_state *)g_slot;
}

static char upper_ascii(char c)
{
    return c >= 'a' && c <= 'z' ? (char)(c - 'a' + 'A') : c;
}

/* The display text of entry i: its name in upper_ascii case, cut to the buffer. */
static const char *item_name(browser_state *s, uint32_t i)
{
    char *out = s->names + (size_t)i * NAME_BYTES;
    const dkm_entry *e = &s->entries[i];
    uint32_t n = e->name_len < NAME_BYTES - 1 ? e->name_len : NAME_BYTES - 1;
    for (uint32_t k = 0; k < n; k++)
        out[k] = upper_ascii(e->name[k]);
    out[n] = 0;
    return out;
}

/* The block of the rows: each array 16-byte aligned. */
static size_t align_16(size_t n)
{
    return (n + 15u) & ~(size_t)15u;
}

/* Arrays for `n` rows. 0: the arena is full, the arrays are as before. */
static int rows_room(browser_state *s, uint32_t n)
{
    const size_t off_items = align_16(n * sizeof(dkm_entry));
    const size_t off_names = off_items + align_16(n * sizeof(dk_browser_item));
    const size_t off_checked = off_names + align_16((size_t)n * NAME_BYTES);
    uint8_t *block;
    if (s->rows && n <= s->room)
        return 1;
    block = dkm_mem_alloc((uint32_t)(off_checked + align_16(n)));
    if (!block)
        return 0;
    dkm_mem_free(s->rows);
    s->rows = block;
    s->room = n;
    s->entries = (dkm_entry *)block;
    s->items = (dk_browser_item *)(block + off_items);
    s->names = (char *)(block + off_names);
    s->checked = block + off_checked;
    return 1;
}

/* The rows from the source, then the items in the model's order. A scan that found more modules than there is room for, with a full arena, shows the rows there is room for until the view is opened again. */
static void rows_from_source(browser_state *s)
{
    const uint32_t found = s->src.count(s->src.ctx);
    const uint32_t n = found > DKRT_SCAN_MAX ? DKRT_SCAN_MAX : found;
    s->count = rows_room(s, n) ? n : s->room;
    for (uint32_t i = 0; i < s->count; i++)
        s->src.entry(s->src.ctx, i, &s->entries[i], &s->checked[i]);
    dkm_browser_set_locked(s->model, (uint32_t)s->src.locked(s->src.ctx));
    dkm_browser_set_listing(s->model, s->src.listing(s->src.ctx));
    dkm_browser_rebuild(s->model, s->entries, s->count);
    for (uint32_t row = 0; row < dkm_browser_count(s->model); row++) {
        uint32_t i = (uint32_t)dkm_browser_entry(s->model, row);
        const dkm_entry *e = &s->entries[i];
        /* a module an apply works on says so in its row too, where the kind tag is */
        s->items[row] = dk_browser_item_make(
            dkm_entry_status(e), item_name(s, i), dk_module_category_word(e->category),
            s->checked[i] ? dk_check_list_mark() : 0,
            e->busy ? dkm_entry_status(e) : dk_module_category_tag(e->category));
    }
}

/* The panel's rows and the bar's text, from the model. Returns the rows read. */
static uint32_t panel_read(browser_state *s)
{
    uint32_t n = dkm_browser_panel_count(s->model);
    if (n > PANEL_MAX)
        n = PANEL_MAX;
    for (uint32_t i = 0; i < n; i++) {
        dkm_browser_panel_item(s->model, i, s->panel_text[i], PANEL_TEXT);
        s->panel_item[i] = s->panel_text[i];
        s->panel_check[i] = (uint8_t)dkm_browser_panel_checked(s->model, i);
    }
    return n;
}

/* A side panel as the model says: open with its page when it is `side`'s, else its edge tab. */
static dk_side_panel_view panel_view(browser_state *s, uint32_t side)
{
    dk_side_panel_view panel = {
        side == 1 ? DK_PANEL_SIDE_LEFT : DK_PANEL_SIDE_RIGHT, 0, 0, 0, 0, 0, 0};
    if (dkm_browser_panel_side(s->model) == side) {
        panel.open = 1;
        panel.count = panel_read(s);
        panel.items = s->panel_item;
        panel.checked = dkm_browser_panel_checks(s->model) ? s->panel_check : 0;
        panel.first = dkm_browser_panel_top(s->model);
        panel.selected = dkm_browser_panel_selected(s->model);
    }
    return panel;
}

/* Row `i` of the INFO page, as the model has it. */
static uint32_t info_row(void *arg, uint32_t i, dkm_row *out)
{
    browser_state *s = arg;
    const uint32_t n = dkm_browser_info_count(s->model);
    out->max = 0;
    if (i < n)
        dkm_browser_info_row(s->model, i, out->label, DKM_INFO_LABEL, out->value, DKM_INFO_VALUE);
    return n;
}

/* The INFO page as the model says. */
static void info_draw(browser_state *s, const dk_canvas *c)
{
    const rows_screen page = {s->names + (size_t)s->info_entry * NAME_BYTES,
                              0,
                              0,
                              info_row,
                              s,
                              dkm_browser_info_top(s->model)};
    const rows_screen_lines lines = rows_screen_draw(c, &page);
    dkm_browser_info_set_lines(s->model, lines.lines, lines.fit);
}

static void view_draw(void *arg, const dk_canvas *c)
{
    browser_state *s = arg;
    int bar = dkm_browser_bar(s->model, s->bar, BAR_TEXT) > 0;
    dk_side_panel_view left, right;
    if (dkm_browser_info_is_open(s->model)) {
        info_draw(s, c);
        return;
    }
    left = panel_view(s, 1);
    right = panel_view(s, 2);
    /* an empty list says why: the menu's word for the card, or none of the kinds in the filter */
    const char *empty = s->src.empty(s->src.ctx);
    if (dkm_browser_empty_result(s->model))
        empty = "NO MODULES OF THIS TYPE";
    else if (!empty)
        empty = "NO MODULES";
    dk_browser_view list = dk_browser_view_make(s->items, dkm_browser_count(s->model));
    /* a notice says its own words: no `FILTER:` label in front */
    dk_search_bar_style plain = dk_search_bar_style_filter();
    plain.label = "";
    const int notice = s->src.safe(s->src.ctx) || s->src.listing(s->src.ctx) != DKM_LIST_WHOLE;
    browser_screen screen = {
        list, &s->scroll, bar ? s->bar : 0, notice ? &plain : 0, &s->bar_scroll, &left, &right};
    browser_screen_rows rows;
    screen.list.cursor = dkm_browser_cursor(s->model);
    screen.list.empty = empty;
    rows = browser_screen_draw(c, &screen);
    /* the page a FUNC move steps by is what this frame shows, not a number the model guesses */
    dkm_browser_set_shown(s->model, rows.list, rows.panel);
}

/* The model, the rows and the block, given back. */
static void view_free(browser_state *s)
{
    dkm_browser_close(s->model);
    dkm_mem_free(s->rows);
    dkm_mem_free(s);
}

static void view_release(menu_view *v)
{
    browser_state *s = (browser_state *)v;
    void (*closed)(void *) = s->src.closed;
    void *ctx = s->src.ctx;
    view_free(s);
    if (closed)
        closed(ctx);
}

/* YES on a row: the menu's change, then the rows again. */
static void view_picked(browser_state *s)
{
    int32_t i = dkm_browser_entry(s->model, dkm_browser_cursor(s->model));
    if (i >= 0) {
        s->src.toggle(s->src.ctx, (uint32_t)i);
        rows_from_source(s);
    }
}

/* INFO in the right panel: the menu's facts for the cursor's module, then the page. */
static void view_info(browser_state *s)
{
    int32_t i = dkm_browser_entry(s->model, dkm_browser_cursor(s->model));
    if (i >= 0) {
        dkm_info info = {0};
        s->src.info(s->src.ctx, (uint32_t)i, &info);
        s->info_entry = (uint32_t)i;
        dkm_browser_info_open(s->model, &s->entries[i], &info);
    }
}

static void view_changed(browser_state *s)
{
    rows_from_source(s);
}

/* SETTINGS... in the right panel: the module's own page, over this view. */
static void view_settings(browser_state *s)
{
    int32_t i = dkm_browser_entry(s->model, dkm_browser_cursor(s->model));
    if (i >= 0)
        s->src.settings(s->src.ctx, (uint32_t)i);
}

static void view_back(browser_state *s)
{
    if (!s->src.back(s->src.ctx))
        browser_view_close();
}

/* What the view does for each answer of the model, by the answer's value (a null entry: the model took the event and there is nothing to do). A table, not a `switch` or a chain of compares: the compiler
   turns those into a jump table in the code, which the ColdFire image check refuses. */
static void (*const on_answer[DKM_INPUT_SETTINGS + 1])(browser_state *) = {
    [DKM_INPUT_PICKED] = view_picked,
    [DKM_INPUT_CHANGED] =
        view_changed, /* the sort or the filter: the rows are another set or order */
    [DKM_INPUT_BACK] = view_back,
    [DKM_INPUT_INFO] = view_info,
    [DKM_INPUT_SETTINGS] = view_settings,
};

/* A key or a turn goes to the list behaviour in the model; the view acts on what it answers. */
static int32_t view_input(void *arg, const dk_input_event *ev)
{
    browser_state *s = arg;
    uint32_t answer = dkm_browser_input(s->model, dk_time_blocks(), ev->kind, ev->control,
                                        ev->flags, ev->delta, ev->coarse);
    if (answer == DKM_INPUT_UNHANDLED)
        return 0;
    if (answer <= DKM_INPUT_SETTINGS && on_answer[answer])
        on_answer[answer](s);
    return 1;
}

int browser_view_open(dk_ui *ui, const browser_source *src)
{
    if (g_slot)
        return BROWSER_OPENED;
    if (!src || !src->count || !src->entry || !src->toggle || !src->info || !src->settings ||
        !src->back || !src->locked || !src->empty || !src->safe || !src->listing)
        return BROWSER_REFUSED;
    if (src->count(src->ctx) >
        DKRT_SCAN_MAX) /* the model holds the scan's entries at most: refuse, never show a cut list */
        return BROWSER_TOO_MANY;
    browser_state *s = dkm_mem_alloc((uint32_t)sizeof *s);
    if (!s)
        return BROWSER_NO_ROOM;
    s->model = dkm_browser_open();
    if (!s->model) {
        dkm_mem_free(s);
        return BROWSER_NO_ROOM;
    }
    s->src.count = src->count;
    s->src.entry = src->entry;
    s->src.toggle = src->toggle;
    s->src.info = src->info;
    s->src.settings = src->settings;
    s->src.back = src->back;
    s->src.locked = src->locked;
    s->src.empty = src->empty;
    s->src.safe = src->safe;
    s->src.listing = src->listing;
    s->src.closed = src->closed;
    s->src.ctx = src->ctx;
    s->view.handle = 0;
    s->view.release = view_release;
    s->rows = 0;
    s->room = 0;
    s->scroll = dk_scroll_text_make();
    s->bar_scroll = dk_scroll_text_make();
    if (!rows_room(s, src->count(src->ctx))) {
        view_free(s);
        return BROWSER_NO_ROOM;
    }
    dkm_browser_set_safe(s->model, (uint32_t)src->safe(src->ctx));
    rows_from_source(s);
    if (!menu_view_open(ui, &s->view, &g_slot, VIEW_ID, view_draw, view_input)) {
        view_free(s);
        return BROWSER_NO_ROOM;
    }
    dkm_browser_connect(
        s->model,
        s->view.handle); /* the chords of the screen that has the focus go to the view pool */
    return BROWSER_OPENED;
}

void browser_view_refresh(void)
{
    if (g_slot)
        rows_from_source(open_view());
}

void browser_view_close(void)
{
    menu_view_close(g_slot);
}

int browser_view_is_open(void)
{
    return g_slot != 0;
}
