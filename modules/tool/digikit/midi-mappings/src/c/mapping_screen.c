/* mapping_screen: see mapping_screen.h. */
#include "mapping_screen.h"

#include "empty_picture.h"

enum {
    FILTER_W = 69,       /* the width of the filter panel: a long group name fits */
    FILTER_NAMES_X = 74, /* the names of the group beside it */
};

static uint32_t filter_draw(const dk_canvas *c, const mapping_screen *s)
{
    dk_side_panel_style style = dk_side_panel_style_stock();
    dk_sub_canvas names =
        dk_canvas_sub(c, FILTER_NAMES_X, 0, (int32_t)c->width - FILTER_NAMES_X, (int32_t)c->height);
    style.left_w = FILTER_W;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    const uint32_t rows = dk_side_panel_draw(c, s->filter, &style);
    dk_detail_list_names_draw(&names.canvas, s->list);
    return rows;
}

mapping_screen_shown mapping_screen_draw(const dk_canvas *c, const mapping_screen *s)
{
    mapping_screen_shown shown = {0, 0};
    if (s->filter) {
        dk_detail_list_advance(c, s->list, s->scroll);
        shown.panel_rows = filter_draw(c, s);
        return shown;
    }
    if (s->list) {
        dk_detail_list_advance(c, s->list, s->scroll);
        shown.list_rows = dk_detail_list_draw(c, s->list);
    } else {
        dk_empty_page_draw(c, &empty_picture, s->empty_words, "LEARN");
    }
    if (s->menu)
        shown.panel_rows = dk_side_panel_draw(c, s->menu, 0);
    return shown;
}
