/* core/ui-components: the text page of a focus (<dk/ui/components/scroll_page.h>, `dk_focus_scroll_page_draw`). Linked into the system package and compiled by the host stories; see side_panel.c. */
#include "ui_components.h"
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/scroll_page.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/layout/list_area.h>

enum { PAGE_PITCH = 8, PAGE_ROW_MAX = 63 };

/* The next row of `text` from `*pos`: its length. A line breaks at the last space or after the last '/' that fits, else where the text stops fitting (at least one character per row). `*pos` moves to the
   start of the next row: past the spaces of the break and past the newline that ends a line. */
static uint32_t page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room)
{
    uint32_t start = *pos, len = 0, cut, brk = 0;
    int32_t used = 0;
    char one[2] = {0, 0};
    while (text[start + len] && text[start + len] != '\n' && len < PAGE_ROW_MAX) {
        int32_t w;
        if (len > 0 && (text[start + len] == ' ' || text[start + len - 1] == '/'))
            brk = len;
        one[0] = text[start + len];
        w = c->text_width(c, one);
        if (used + w > room && len > 0)
            break;
        used += w;
        len++;
    }
    cut = len;
    if (text[start + len] && text[start + len] != '\n' && brk > 0)
        cut = brk;
    *pos = start + cut;
    while (text[*pos] == ' ')
        (*pos)++;
    if (text[*pos] == '\n')
        (*pos)++;
    return cut;
}

/* The box of the rows and the bar of a page box, and the room of a row's text. */
static int32_t page_layout(const dk_canvas *c, dk_sub_canvas *area, dk_sub_canvas *bar,
                           dk_scrollbar_style *bar_style)
{
    *bar_style = dk_scrollbar_style_stock();
    dk_layout_list_area_w(c, bar_style->width, area, bar);
    return (int32_t)area->canvas.width - 2;
}

static int32_t page_can_draw(const dk_canvas *c, const char *text)
{
    return c && text && c->fill_rect && c->text && c->text_width && c->width >= 1;
}

/* The rows of `text` wrapped for the box `c`. */
static uint32_t page_rows(const dk_canvas *c, const char *text)
{
    dk_scrollbar_style bar_style;
    dk_sub_canvas area, bar;
    int32_t room = page_layout(c, &area, &bar, &bar_style);
    uint32_t pos = 0, rows = 0;
    while (text[pos]) {
        page_row(c, text, &pos, room);
        rows++;
    }
    return rows;
}

uint32_t dk_scroll_page_draw(const dk_canvas *c, const char *text, uint32_t first)
{
    dk_scrollbar_style bar_style;
    dk_sub_canvas area, bar;
    uint32_t fit, rows = 0, pos = 0, k = 0;
    int32_t room;
    if (!page_can_draw(c, text))
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    fit = c->height / PAGE_PITCH;
    room = page_layout(c, &area, &bar, &bar_style);
    while (text[pos]) {
        uint32_t from = pos, n = page_row(c, text, &pos, room);
        if (k >= first && k < first + fit) {
            char line[PAGE_ROW_MAX + 1];
            dk_sub_canvas row = dk_canvas_sub(&area.canvas, 0, (int32_t)(k - first) * PAGE_PITCH,
                                              (int32_t)area.canvas.width, PAGE_PITCH);
            dk_column_spec spec = {DK_COLUMN_FLEX, 0, 0};
            dk_column_cell cell;
            dk_column_row_view view;
            for (uint32_t i = 0; i < n; i++)
                line[i] = text[from + i];
            line[n] = 0;
            cell.text = line;
            cell.align = DK_ALIGN_LEFT;
            view.glyph = 0;
            view.count = 1;
            view.spec = &spec;
            view.cell = &cell;
            dk_column_row_draw(&row.canvas, &view, 0, 0, 0);
        }
        k++;
    }
    rows = k;
    if (rows > fit)
        dk_scrollbar_draw(&bar.canvas, first, fit, rows, &bar_style);
    return fit;
}

uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const char *text)
{
    uint32_t fit;
    if (!page_can_draw(c, text))
        return 0;
    fit = c->height / PAGE_PITCH;
    dk_focus_scroll_set(focus, scroll, page_rows(c, text), fit);
    return dk_scroll_page_draw(c, text, dk_focus_scroll_top(focus, scroll));
}
