/* The views of the DIGIKIT root, ABOUT, HEALTH and MEMORY (pages_view.h). */
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk_glyphs.h>
#include <dk/ui/ui.h>
#include "pages_view.h"
#include "dkm_browser.h" /* dkm_mem_alloc and dkm_mem_free */
#include "root_screen.h"
#include "rows_screen.h"
#include "menu_view.h"

/* What every page view has first. */
typedef struct page_base {
    menu_view view;
    dkm_page *page;
} page_base;

typedef struct root_view {
    page_base base;
    pages_root menu;
    char rows[DKM_ROOT_ROWS][DKM_ROOT_TEXT];
    const char *text[DKM_ROOT_ROWS];
    uint32_t count;
} root_view;

typedef struct rows_view {
    page_base base;
    pages_page what;
    uint64_t facts[]; /* the caller's */
} rows_view;

static menu_view *g_root, *g_page;

static void page_release(menu_view *v)
{
    page_base *p = (page_base *)v;
    dkm_page_close(p->page);
    dkm_mem_free((uint8_t *)p);
}

/* A new view state of `size` bytes with its page model, or NULL. */
static page_base *page_new(uint32_t size, uint32_t kind)
{
    page_base *p = (page_base *)dkm_mem_alloc(size);
    if (!p)
        return 0;
    p->page = dkm_page_open(kind);
    if (!p->page) {
        dkm_mem_free((uint8_t *)p);
        return 0;
    }
    p->view.handle = 0;
    p->view.release = page_release;
    return p;
}

static int page_show(dk_ui *ui, page_base *p, menu_view **slot, const char *id,
                     void (*draw)(void *, const dk_canvas *),
                     int32_t (*input)(void *, const dk_input_event *))
{
    if (!menu_view_open(ui, &p->view, slot, id, draw, input)) {
        page_release(&p->view);
        return 0;
    }
    dkm_page_connect(p->page, p->view.handle);
    return 1;
}

/* A key or a turn to the page's behaviour. 0: the view does not use it. NO closes the view. */
static uint32_t page_input(page_base *p, const dk_input_event *ev, uint32_t *row)
{
    const uint32_t answer = dkm_page_input(p->page, dk_time_blocks(), ev->kind, ev->control,
                                           ev->flags, ev->delta, ev->coarse, row);
    if (answer == DKM_PAGE_BACK)
        menu_view_close(&p->view);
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
    v = (root_view *)page_new((uint32_t)sizeof *v, DKM_PAGE_MENU);
    if (!v)
        return 0;
    v->menu.safe = menu->safe;
    v->menu.picked = menu->picked;
    v->count = dkm_root_rows(menu->safe(), v->rows);
    for (uint32_t i = 0; i < v->count; i++)
        v->text[i] = v->rows[i];
    dkm_page_set_rows(v->base.page, v->count, DKM_ROOT_ROWS);
    return page_show(ui, &v->base, &g_root, "digikit", root_draw, root_input);
}

static void rows_draw(void *arg, const dk_canvas *c)
{
    rows_view *v = arg;
    const rows_screen screen = {v->what.title,  v->what.logo ? &dk_glyph_brand_logo : 0,
                                v->what.gauges, v->what.row,
                                v->facts,       dkm_page_top(v->base.page)};
    const rows_screen_lines lines = rows_screen_draw(c, &screen);
    dkm_page_set_rows(v->base.page, lines.lines, lines.fit);
}

static int32_t rows_input(void *arg, const dk_input_event *ev)
{
    uint32_t row;
    return page_input(arg, ev, &row) != DKM_PAGE_UNHANDLED;
}

void *pages_page_open(dk_ui *ui, const pages_page *page, uint32_t bytes)
{
    rows_view *v;
    if (g_page)
        return 0;
    v = (rows_view *)page_new((uint32_t)sizeof *v + bytes, DKM_PAGE_SCROLL);
    if (!v)
        return 0;
    v->what.title = page->title;
    v->what.logo = page->logo;
    v->what.gauges = page->gauges;
    v->what.row = page->row;
    return page_show(ui, &v->base, &g_page, "page", rows_draw, rows_input) ? v->facts : 0;
}

int pages_page_is_open(void)
{
    return g_page != 0;
}
