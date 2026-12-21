/* The MODULES browser view (browser_view.h). One view at a time: `g_view` points at the arena block that holds the view's whole state, or is NULL. */
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk/shared/module_words.h>
#include <dk/ui/ui.h>
#include "dkrt.h"
#include "browser_view.h"

#define VIEW_ID "modules" /* the view's identity for this module (dk_ui_view_desc.id) */
#define NAME_BYTES 64     /* a module name: a store path holds 63 characters at most */
#define PANEL_MAX 16 /* the rows of a panel page the view draws (the model's pages are 8 at most) */
#define PANEL_TEXT 32 /* a panel row's text, as the side panel cuts it */
#define BAR_TEXT 64   /* the filter bar's text: the kinds in the filter and `+n HIDDEN` */

typedef struct browser_state {
    browser_source src;
    dkm_browser *model;
    dk_ui_view *handle;
    dk_scroll_text scroll;
    dk_scroll_text bar_scroll; /* the filter bar's text, when it is wider than its room */
    /* what the model says about the left panel and the bar, read again for each frame */
    char panel_text[PANEL_MAX][PANEL_TEXT];
    const char *panel_item[PANEL_MAX];
    uint8_t panel_check[PANEL_MAX];
    char bar[BAR_TEXT];
    /* one array each, count long, carved from the same block */
    dkm_entry *entries;
    dk_browser_item *items; /* in row order: what the list draws */
    char *names; /* NAME_BYTES each, in entry order: the upper_ascii-case text the items point at */
    uint8_t *checked; /* in entry order */
} browser_state;

static browser_state *g_view;

const char *browser_status_word(const dkm_entry *e)
{
    if (e->too_big)
        return "TOO BIG";
    if (e->pending == 1)
        return "WILL LOAD";
    if (e->pending == 2)
        return "WILL UNLOAD";
    if (e->loaded)
        return "LOADED";
    return 0;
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

/* The rows from the source, then the items in the model's order. */
static void rows_from_source(browser_state *s)
{
    for (uint32_t i = 0; i < s->src.count; i++)
        s->src.entry(s->src.ctx, i, &s->entries[i], &s->checked[i]);
    dkm_browser_rebuild(s->model, s->entries, s->src.count);
    for (uint32_t row = 0; row < dkm_browser_count(s->model); row++) {
        uint32_t i = (uint32_t)dkm_browser_entry(s->model, row);
        const dkm_entry *e = &s->entries[i];
        dk_browser_item *it = &s->items[row];
        it->left = browser_status_word(e);
        it->name = item_name(s, i);
        it->right = dk_module_category_word(e->category);
        it->mark = s->checked[i] ? dk_check_list_mark() : 0;
        it->tag = dk_module_category_tag(e->category);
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

/* The left panel over the screen: open with its page, or its edge tab. */
static void panel_draw(const dk_canvas *c, browser_state *s)
{
    dk_side_panel_view panel = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
    if (dkm_browser_panel_open(s->model)) {
        panel.open = 1;
        panel.count = panel_read(s);
        panel.items = s->panel_item;
        panel.checked = dkm_browser_panel_checks(s->model) ? s->panel_check : 0;
        panel.first = dkm_browser_panel_top(s->model);
        panel.selected = dkm_browser_panel_selected(s->model);
    }
    dk_side_panel_draw(c, &panel, 0);
}

static void view_draw(void *arg, const dk_canvas *c)
{
    browser_state *s = arg;
    const dk_browser_list_style style = dk_browser_list_style_checks();
    const dk_search_bar_style filter = dk_search_bar_style_filter();
    int bar = dkm_browser_bar(s->model, s->bar, BAR_TEXT) > 0;
    /* an empty list says why: no module on the card, or none of the kinds in the filter */
    const char *empty =
        dkm_browser_empty_result(s->model) ? "NO MODULES OF THIS TYPE" : "NO MODULES";
    dk_browser_view view = {s->items, dkm_browser_count(s->model), dkm_browser_cursor(s->model),
                            empty, &s->scroll};
    dk_sub_canvas title, body, list;
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2];
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    title = part[0];
    body = part[1];
    /* the list leaves room for the left panel's tab, and ends above the filter bar, so its lowest row is cut there */
    list =
        dk_layout_inset(&body.canvas, DK_PANEL_MAIN_X_WITH_LEFT, 0, 0, bar ? DK_SEARCH_BAR_H : 0);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_browser_list_advance(&list.canvas, &view, &s->scroll, &style);
    dk_title_bar_draw(&title.canvas, "MODULES", 0);
    dk_browser_list_draw(&list.canvas, &view, &style);
    if (bar) {
        dk_sub_canvas foot =
            dk_layout_place(c, (int32_t)c->width, DK_SEARCH_BAR_H, DK_ALIGN_LEFT, DK_ALIGN_BOTTOM);
        dk_search_bar_advance(&foot.canvas, s->bar, &s->bar_scroll, &filter);
        dk_search_bar_draw_scrolling(&foot.canvas, s->bar, &s->bar_scroll, &filter);
    }
    panel_draw(c, s);
}

static void view_released(void *arg)
{
    browser_state *s = arg;
    void (*closed)(void *) = s->src.closed;
    void *ctx = s->src.ctx;
    dkm_browser_close(s->model);
    dkm_mem_free(s);
    g_view = 0;
    if (closed)
        closed(ctx);
}

/* A key or a turn goes to the list behaviour in the model; the view acts on what it answers. */
static int32_t view_input(void *arg, const dk_input_event *ev)
{
    browser_state *s = arg;
    switch (dkm_browser_input(s->model, dk_time_blocks(), ev->kind, ev->control, ev->flags,
                              ev->delta, ev->coarse)) {
    case DKM_INPUT_PICKED: {
        int32_t i = dkm_browser_entry(s->model, dkm_browser_cursor(s->model));
        if (i >= 0) {
            s->src.toggle(s->src.ctx, (uint32_t)i);
            rows_from_source(s);
        }
        return 1;
    }
    case DKM_INPUT_CHANGED: /* the sort or the filter: the rows are another set or order */
        rows_from_source(s);
        return 1;
    case DKM_INPUT_BACK:
        browser_view_close();
        return 1;
    case DKM_INPUT_UNHANDLED:
        return 0;
    default:
        return 1;
    }
}

/* The block: the state, then the arrays, each 16-byte aligned. */
static size_t align_16(size_t n)
{
    return (n + 15u) & ~(size_t)15u;
}

int browser_view_open(dk_ui *ui, const browser_source *src)
{
    if (g_view)
        return BROWSER_OPENED;
    if (!src || !src->entry || !src->toggle)
        return BROWSER_REFUSED;
    if (src->count >
        DKRT_SCAN_MAX) /* the model holds the scan's entries at most: refuse, never show a cut list */
        return BROWSER_TOO_MANY;
    size_t n = src->count;
    size_t off_entries = align_16(sizeof(browser_state));
    size_t off_items = off_entries + align_16(n * sizeof(dkm_entry));
    size_t off_names = off_items + align_16(n * sizeof(dk_browser_item));
    size_t off_checked = off_names + align_16(n * NAME_BYTES);
    size_t total = off_checked + align_16(n);
    uint8_t *block = dkm_mem_alloc((uint32_t)total);
    if (!block)
        return BROWSER_NO_ROOM;
    browser_state *s = (browser_state *)block;
    s->model = dkm_browser_open();
    if (!s->model) {
        dkm_mem_free(block);
        return BROWSER_NO_ROOM;
    }
    s->src.count = src->count;
    s->src.entry = src->entry;
    s->src.toggle = src->toggle;
    s->src.closed = src->closed;
    s->src.ctx = src->ctx;
    s->handle = 0;
    s->scroll = dk_scroll_text_make();
    s->bar_scroll = dk_scroll_text_make();
    s->entries = (dkm_entry *)(block + off_entries);
    s->items = (dk_browser_item *)(block + off_items);
    s->names = (char *)(block + off_names);
    s->checked = block + off_checked;
    rows_from_source(s);
    dk_ui_view_desc desc = {sizeof desc, VIEW_ID, 0, view_draw, view_input, view_released, s, 0, 0};
    s->handle = dk_ui_view_open(ui, &desc);
    if (!s->handle) {
        dkm_browser_close(s->model);
        dkm_mem_free(block);
        return BROWSER_NO_ROOM;
    }
    g_view = s;
    return BROWSER_OPENED;
}

void browser_view_refresh(void)
{
    if (g_view)
        rows_from_source(g_view);
}

void browser_view_close(void)
{
    if (g_view && g_view->handle)
        dk_ui_view_close(g_view->handle);
}

int browser_view_is_open(void)
{
    return g_view != 0;
}
