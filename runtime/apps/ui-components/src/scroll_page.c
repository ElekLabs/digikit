/* core/ui-components: the text page of a focus (<dk/ui/components/scroll_page.h>, `dk_focus_scroll_page_draw`). Linked into the system package and compiled by the host stories; see side_panel.c. */
#include "ui_components.h"
#include <dk/ui/components/column_row.h>
#include "scroll_page.h"
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/layout/list_area.h>

/* a row is drawn through a sub canvas, which draws at most DK_SUB_TEXT_MAX characters (the NUL not counted): a longer row would lose its end */
enum { PAGE_PITCH = 8, PAGE_ROW_MAX = DK_SUB_TEXT_MAX };

/* The next row of the line `text` from `*pos`: its length. A line breaks at the last space or after the last '/' that fits, else where the text stops fitting (at least one character per row). `*pos` moves
   to the start of the next row: past the spaces of the break; it is the length of the line when the line is done. */
static uint32_t page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room)
{
    uint32_t start = *pos, len = 0, cut, brk = 0;
    int32_t used = 0;
    char one[2] = {0, 0};
    /* a width is the glyphs plus the font's spacing between neighbours, so a row summed character by character adds that spacing itself */
    const int32_t gap = c->text_width(c, "..") - 2 * c->text_width(c, ".");
    while (text[start + len] && len < PAGE_ROW_MAX) {
        int32_t w;
        if (len > 0 && (text[start + len] == ' ' || text[start + len - 1] == '/'))
            brk = len;
        one[0] = text[start + len];
        w = c->text_width(c, one) + (len > 0 ? gap : 0);
        if (used + w > room && len > 0)
            break;
        used += w;
        len++;
    }
    cut = len;
    if (text[start + len] && brk > 0)
        cut = brk;
    *pos = start + cut;
    while (text[*pos] == ' ')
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

static int32_t page_can_draw(const dk_canvas *c, const dk_page_lines *lines)
{
    return c && lines && lines->count && lines->line && c->fill_rect && c->text && c->text_width &&
           c->width >= 1;
}

/* The rows of `lines` wrapped for the box `c`. */
uint32_t dk_scroll_page_rows(const dk_canvas *c, const dk_page_lines *lines)
{
    dk_scrollbar_style bar_style;
    dk_sub_canvas area, bar;
    int32_t room = page_layout(c, &area, &bar, &bar_style);
    uint32_t n = lines->count(lines->arg), rows = 0;
    for (uint32_t i = 0; i < n; i++) {
        const char *text = lines->line(lines->arg, i);
        uint32_t pos = 0;
        do
            page_row(c, text, &pos, room), rows++;
        while (text[pos]);
    }
    return rows;
}

uint32_t dk_scroll_page_draw(const dk_canvas *c, const dk_page_lines *lines, uint32_t first)
{
    dk_scrollbar_style bar_style;
    dk_sub_canvas area, bar;
    uint32_t fit, k = 0, n;
    int32_t room;
    if (!page_can_draw(c, lines))
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    fit = c->height / PAGE_PITCH;
    room = page_layout(c, &area, &bar, &bar_style);
    n = lines->count(lines->arg);
    for (uint32_t i = 0; i < n; i++) {
        const char *text = lines->line(lines->arg, i);
        uint32_t pos = 0;
        do {
            uint32_t from = pos, len = page_row(c, text, &pos, room);
            if (k >= first && k < first + fit) {
                char row[PAGE_ROW_MAX + 1];
                dk_sub_canvas box =
                    dk_canvas_sub(&area.canvas, 0, (int32_t)(k - first) * PAGE_PITCH,
                                  (int32_t)area.canvas.width, PAGE_PITCH);
                dk_column_spec spec = {DK_COLUMN_FLEX, 0, 0};
                dk_column_cell cell;
                dk_column_row_view view;
                for (uint32_t j = 0; j < len; j++)
                    row[j] = text[from + j];
                row[len] = 0;
                cell.text = row;
                cell.align = DK_ALIGN_LEFT;
                view.glyph = 0;
                view.count = 1;
                view.spec = &spec;
                view.cell = &cell;
                dk_column_row_draw(&box.canvas, &view, 0, 0, 0);
            }
            k++;
        } while (text[pos]);
    }
    if (k > fit)
        dk_scrollbar_draw(&bar.canvas, first, fit, k, &bar_style);
    return fit;
}
