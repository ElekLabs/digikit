/* The INFO page's screen (info_screen.h). */
#include <dk/ui/screens/info_screen.h>

void info_rows_draw(const dk_canvas *area, const char *const *labels, const char *const *values,
                    uint32_t first, uint32_t count)
{
    const dk_scrollbar_style bar_style = dk_scrollbar_style_stock();
    const uint32_t fit = dk_layout_list_visible(area, DK_LIST_COMPACT_PITCH);
    const int scrolls = count > fit;
    dk_sub_canvas list = {0}, bar = {0};
    uint32_t shown;
    if (scrolls)
        dk_layout_list_area(area, &list, &bar);
    else
        list = dk_canvas_sub(area, 0, 0, (int32_t)area->width, (int32_t)area->height);
    {
        const dk_column_spec spec[2] = {{DK_COLUMN_FIXED,
                                         dk_layout_widest_text(&list.canvas, labels, count),
                                         DK_BROWSER_TAG_GAP},
                                        {DK_COLUMN_FLEX, 0, 0}};
        const uint32_t room = first < count ? count - first : 0;
        shown = fit < room ? fit : room;
        for (uint32_t i = 0; i < shown; i++) {
            const dk_sub_canvas row =
                dk_canvas_sub(&list.canvas, 0, (int32_t)i * DK_LIST_COMPACT_PITCH,
                              (int32_t)list.canvas.width, DK_LIST_COMPACT_PITCH);
            const dk_column_cell cell[2] = {{labels[first + i], DK_ALIGN_LEFT},
                                            {values[first + i], DK_ALIGN_LEFT}};
            const dk_column_row_view view = {0, 2, spec, cell};
            dk_column_row_draw(&row.canvas, &view, 0, 0, 0);
        }
    }
    if (scrolls)
        dk_scrollbar_draw(&bar.canvas, first, fit, count, &bar_style);
}

uint32_t info_screen_fit(const dk_canvas *c)
{
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2];
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    return dk_layout_list_visible(&part[1].canvas, DK_LIST_COMPACT_PITCH);
}

void info_screen_draw(const dk_canvas *c, const info_screen *s)
{
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2];
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&part[0].canvas, s->title, 0);
    info_rows_draw(&part[1].canvas, s->labels, s->values, s->first, s->count);
}
