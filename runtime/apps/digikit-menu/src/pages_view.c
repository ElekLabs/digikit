/* The views of the DIGIKIT root, ABOUT, HEALTH and MEMORY (pages_view.h). */
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk_glyphs.h>
#include <dk/ui/ui.h>
#include "pages_view.h"
#include "dkm_browser.h" /* dkm_mem_alloc and dkm_mem_free */
#include "root_screen.h"
#include "about_screen.h"
#include "gauge_screen.h"

/* What every page view has first. `slot` names the pointer to the view's state, cleared when the view is gone. */
typedef struct page_base {
    dkm_page *page;
    dk_ui_view *handle;
    struct page_base **slot;
} page_base;

typedef struct root_view {
    page_base base;
    pages_root menu;
    char rows[DKM_ROOT_ROWS][DKM_ROOT_TEXT];
    const char *text[DKM_ROOT_ROWS];
    uint32_t count;
} root_view;

typedef struct about_view {
    page_base base;
    dkm_about_page facts;
    const char *problems[DKM_ABOUT_PROBLEMS];
    const char *labels[DKM_ABOUT_ROWS];
    const char *values[DKM_ABOUT_ROWS];
} about_view;

typedef struct gauge_view {
    page_base base;
    const char *title;
    uint32_t (*fill)(dkm_gauge *out, uint32_t cap);
    uint32_t count;
    dkm_gauge rows[PAGES_GAUGES];
} gauge_view;

static page_base *g_root, *g_about_view, *g_gauge;

static void page_released(void *arg)
{
    page_base *p = arg;
    *p->slot = 0;
    dkm_page_close(p->page);
    dkm_mem_free((uint8_t *)p);
}

/* A new view state of `size` bytes with its page model, or NULL. */
static page_base *page_new(uint32_t size, uint32_t kind, page_base **slot)
{
    page_base *p = (page_base *)dkm_mem_alloc(size);
    if (!p)
        return 0;
    p->page = dkm_page_open(kind);
    if (!p->page) {
        dkm_mem_free((uint8_t *)p);
        return 0;
    }
    p->handle = 0;
    p->slot = slot;
    return p;
}

static int page_show(dk_ui *ui, page_base *p, const char *id,
                     void (*draw)(void *, const dk_canvas *),
                     int32_t (*input)(void *, const dk_input_event *))
{
    dk_ui_view_desc desc = {sizeof desc, id, 0, draw, input, page_released, p, 0, 0};
    p->handle = dk_ui_view_open(ui, &desc);
    if (!p->handle) {
        dkm_page_close(p->page);
        dkm_mem_free((uint8_t *)p);
        return 0;
    }
    dkm_page_connect(p->page, p->handle);
    *p->slot = p;
    return 1;
}

/* A key or a turn to the page's behaviour. 0: the view does not use it. NO closes the view. */
static uint32_t page_input(page_base *p, const dk_input_event *ev, uint32_t *row)
{
    const uint32_t answer = dkm_page_input(p->page, dk_time_blocks(), ev->kind, ev->control,
                                           ev->flags, ev->delta, ev->coarse, row);
    if (answer == DKM_PAGE_BACK)
        dk_ui_view_close(p->handle);
    return answer;
}

static void root_draw(void *arg, const dk_canvas *c)
{
    root_view *v = arg;
    const root_screen screen = {&dk_glyph_brand_logo_medium, v->text, v->count,
                                dkm_page_cursor(v->base.page)};
    dkm_page_set_rows(v->base.page, v->count, root_screen_draw(c, &screen));
}

static int32_t root_input(void *arg, const dk_input_event *ev)
{
    root_view *v = arg;
    uint32_t row = 0;
    const uint32_t answer = page_input(&v->base, ev, &row);
    if (answer == DKM_PAGE_PICKED)
        v->menu.picked(dkm_root_action(v->menu.safe(), row));
    return answer != DKM_PAGE_UNHANDLED;
}

int pages_root_open(dk_ui *ui, const pages_root *menu)
{
    root_view *v;
    if (g_root)
        return 1;
    v = (root_view *)page_new((uint32_t)sizeof *v, DKM_PAGE_MENU, &g_root);
    if (!v)
        return 0;
    v->menu.safe = menu->safe;
    v->menu.picked = menu->picked;
    v->count = dkm_root_rows(menu->safe(), v->rows);
    for (uint32_t i = 0; i < v->count; i++)
        v->text[i] = v->rows[i];
    dkm_page_set_rows(v->base.page, v->count, DKM_ROOT_ROWS);
    return page_show(ui, &v->base, "digikit", root_draw, root_input);
}

static void about_draw(void *arg, const dk_canvas *c)
{
    about_view *v = arg;
    const about_screen screen = {&dk_glyph_brand_logo,
                                 v->problems,
                                 v->facts.problem_count,
                                 v->labels,
                                 v->values,
                                 DKM_ABOUT_ROWS,
                                 dkm_page_top(v->base.page)};
    const about_screen_lines lines = about_screen_draw(c, &screen);
    dkm_page_set_rows(v->base.page, lines.lines, lines.fit);
}

static int32_t plain_input(void *arg, const dk_input_event *ev)
{
    uint32_t row;
    return page_input(arg, ev, &row) != DKM_PAGE_UNHANDLED;
}

int pages_about_open(dk_ui *ui, void (*fill)(dkm_about_page *out))
{
    about_view *v;
    if (g_about_view)
        return 1;
    v = (about_view *)page_new((uint32_t)sizeof *v, DKM_PAGE_SCROLL, &g_about_view);
    if (!v)
        return 0;
    fill(&v->facts);
    for (uint32_t i = 0; i < DKM_ABOUT_PROBLEMS; i++)
        v->problems[i] = v->facts.problem[i];
    for (uint32_t i = 0; i < DKM_ABOUT_ROWS; i++) {
        v->labels[i] = v->facts.label[i];
        v->values[i] = v->facts.value[i];
    }
    return page_show(ui, &v->base, "about", about_draw, plain_input);
}

static void gauge_draw(void *arg, const dk_canvas *c)
{
    gauge_view *v = arg;
    const gauge_screen screen = {v->title, v->rows, v->count, dkm_page_top(v->base.page)};
    dkm_page_set_rows(v->base.page, v->count, gauge_screen_draw(c, &screen));
}

int pages_gauge_open(dk_ui *ui, const char *title, uint32_t (*fill)(dkm_gauge *out, uint32_t cap))
{
    gauge_view *v;
    if (g_gauge)
        return 1;
    v = (gauge_view *)page_new((uint32_t)sizeof *v, DKM_PAGE_SCROLL, &g_gauge);
    if (!v)
        return 0;
    v->title = title;
    v->fill = fill;
    v->count = fill(v->rows, PAGES_GAUGES);
    return page_show(ui, &v->base, "gauges", gauge_draw, plain_input);
}

void pages_gauge_refresh(void)
{
    gauge_view *v = (gauge_view *)g_gauge;
    if (v)
        v->count = v->fill(v->rows, PAGES_GAUGES);
}

int pages_gauge_is_open(void)
{
    return g_gauge != 0;
}
