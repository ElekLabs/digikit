/* core/ui-components: the detail list (<dk/ui/components/detail_list.h>). Compiled into whoever uses it (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>

/* The one place of the word that says that a list is narrowed to one group. */
static const char only_word[] = "ONLY";

static dk_detail_list_item item_at(const dk_detail_list_view *v, uint32_t index)
{
    dk_detail_list_item it = {0};
    if (v->item)
        v->item(v->arg, index, &it);
    else if (v->items)
        it = v->items[index];
    return it;
}

/* The row to open, into `it`: the cursor's row, or the last item before it when the cursor is past the end or on a heading (the first item after it when there is none before).
   `count` when there is no item. */
static uint32_t opened_row(const dk_detail_list_view *v, dk_detail_list_item *it)
{
    uint32_t at;
    if (!v->count || (!v->items && !v->item))
        return v->count;
    at = v->cursor < v->count ? v->cursor : v->count - 1;
    *it = item_at(v, at);
    while (it->header && at > 0)
        *it = item_at(v, --at);
    while (it->header && at + 1 < v->count)
        *it = item_at(v, ++at);
    return it->header ? v->count : at;
}

static void heading(const dk_canvas *c, const dk_detail_list_view *v)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_stock();
    dk_sub_canvas steps = dk_title_bar_plain_draw(c, v->icon, v->narrowed ? only_word : v->group,
                                                  dk_page_dots_steps_width(v->steps.pages), &style);
    if (v->narrowed && v->group)
        c->text(c, style.text_x + c->text_width(c, only_word) + DK_DETAIL_ONLY_GAP, style.text_y,
                v->group);
    dk_page_dots_steps_draw(&steps.canvas, v->steps.page, v->steps.pages, 0);
}

static void block_box(dk_sub_canvas *box, const dk_canvas *c, const dk_detail_list_item *it)
{
    dk_canvas_sub_into(box, c, DK_DETAIL_BLOCK_X, DK_DETAIL_BLOCK_Y, DK_DETAIL_BLOCK_W,
                       it->state ? DK_DETAIL_BLOCK_STATE_H : DK_DETAIL_BLOCK_H);
}

/* The opened row; returns the top row of the first one-line row below it. */
static int32_t opened(const dk_canvas *c, dk_sub_canvas *box, const dk_detail_list_view *v,
                      const dk_detail_list_item *it)
{
    dk_detail_row row = {0};
    row.left = it->left ? it->left : it->value;
    row.keys = it->keys;
    row.right = it->right;
    row.state = it->state;
    row.signal = v->signal;
    row.device = v->device;
    block_box(box, c, it);
    dk_detail_row_draw(&box->canvas, &row, it->name, v->scroll);
    return DK_DETAIL_BLOCK_Y + (int32_t)box->canvas.height + DK_DETAIL_ROW_GAP;
}

/* A one-line row with its top at `y`: the name, and the value or the keys at the right when they fit beside it. */
static void closed(const dk_canvas *c, dk_sub_canvas *box, const dk_detail_list_view *v,
                   const dk_detail_list_item *it, int32_t y)
{
    int32_t width, at;
    dk_canvas_sub_into(box, c, DK_DETAIL_ROW_X, y, DK_DETAIL_ROW_RIGHT - DK_DETAIL_ROW_X, 7);
    if (it->name)
        box->canvas.text(&box->canvas, 0, 0, it->name);
    width = it->value ? c->text_width(c, it->value)
                      : dk_key_caps_width(c, &it->keys, v->device, DK_KEY_CAPS_SMALL);
    if ((it->name ? c->text_width(c, it->name) : 0) + DK_DETAIL_VALUE_GAP + width >
        DK_DETAIL_ROW_RIGHT - DK_DETAIL_ROW_X - 1)
        return;
    at = DK_DETAIL_ROW_RIGHT - width;
    if (it->value) {
        c->text(c, at, y, it->value);
    } else if (width) {
        dk_canvas_sub_into(box, c, at, y - DK_KEY_CAPS_SMALL_TEXT_Y, width, DK_KEY_CAPS_SMALL_H);
        dk_key_caps_draw(&box->canvas, &it->keys, v->device, DK_KEY_CAPS_SMALL);
    }
    if (it->alert)
        c->text(c, at - DK_DETAIL_ALERT_X, y, "!");
}

static void scroll_bar(const dk_canvas *c, dk_sub_canvas *box, const dk_detail_list_view *v,
                       uint32_t cursor, uint32_t holds)
{
    dk_scrollbar_style style = dk_scrollbar_style_stock_narrow();
    style.width = DK_DETAIL_SCROLL_W;
    dk_canvas_sub_into(box, c, DK_DETAIL_SCROLL_X, DK_DETAIL_BLOCK_Y, DK_DETAIL_SCROLL_W,
                       DK_DETAIL_SCROLL_H);
    dk_scrollbar_draw(&box->canvas, v->item_count ? v->item_position : cursor, holds,
                      v->item_count ? v->item_count : v->count, &style);
}

uint32_t dk_detail_list_draw(const dk_canvas *c, const dk_detail_list_view *view)
{
    /* the items that the box holds: the opened row without a state line, and the rows below it */
    const uint32_t holds =
        2 + (DK_DETAIL_ROW_LAST_Y - DK_DETAIL_BLOCK_Y - DK_DETAIL_BLOCK_H - DK_DETAIL_ROW_GAP) /
                DK_DETAIL_ROW_PITCH;
    dk_detail_list_item it;
    dk_sub_canvas box;
    uint32_t cursor;
    int32_t y;
    if (!c || !view || !c->fill_rect || !c->text || !c->text_width)
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    heading(c, view);
    cursor = opened_row(view, &it);
    if (cursor >= view->count)
        return 0;
    y = opened(c, &box, view, &it);
    for (uint32_t i = cursor + 1; i < view->count && y <= DK_DETAIL_ROW_LAST_Y; i++) {
        it = item_at(view, i);
        if (it.header) {
            /* a heading only when a row of its group follows, and fits under it */
            if (i + 1 >= view->count || item_at(view, i + 1).header)
                continue;
            it = item_at(view, i); /* the call above may have reused the texts */
            y += DK_DETAIL_GROUP_GAP;
            if (y + DK_DETAIL_ROW_PITCH > DK_DETAIL_ROW_LAST_Y)
                break;
            if (it.name)
                c->text(c, DK_DETAIL_GROUP_X, y, it.name);
        } else {
            closed(c, &box, view, &it, y);
        }
        y += DK_DETAIL_ROW_PITCH;
    }
    scroll_bar(c, &box, view, cursor, holds);
    if (view->hint) {
        /* the hint takes the bottom rows of the list */
        c->fill_rect(c, 0, DK_DETAIL_HINT_CLEAR_Y, DK_DETAIL_BLOCK_X + DK_DETAIL_BLOCK_W,
                     (int32_t)c->height - 1, 0);
        dk_canvas_sub_into(&box, c, 0, DK_DETAIL_HINT_Y, (int32_t)c->width, DK_EMPTY_PAGE_HINT_H);
        dk_empty_page_hint_draw(&box.canvas, view->hint);
    }
    return holds;
}

void dk_detail_list_advance(const dk_canvas *c, const dk_detail_list_view *view,
                            dk_scroll_text *state)
{
    dk_detail_list_item it;
    dk_sub_canvas box;
    if (!c || !view || !state || opened_row(view, &it) >= view->count)
        return;
    block_box(&box, c, &it);
    dk_detail_row_advance(&box.canvas, it.name, state);
}

static void browser_row(void *arg, uint32_t index, dk_browser_item *out)
{
    const dk_detail_list_item it = item_at(arg, index);
    out->name = it.name;
    out->header = it.header;
}

dk_browser_view dk_detail_list_rows(const dk_detail_list_view *view)
{
    dk_browser_view rows = dk_browser_view_make(0, view->count);
    /* the cast drops const only: `browser_row` reads the view */
    rows.arg = (void *)view;
    rows.item = browser_row;
    return rows;
}

void dk_detail_list_names_draw(const dk_canvas *c, const dk_detail_list_view *view)
{
    int32_t y = DK_DETAIL_NAMES_Y;
    dk_sub_canvas line;
    if (!c || !view || !c->text || !c->text_in)
        return;
    dk_canvas_sub_into(&line, c, 0, DK_DETAIL_NAMES_TITLE_Y, (int32_t)c->width, DK_DETAIL_NAMES_H);
    dk_scroll_text_draw_in(&line.canvas, DK_FONT_SMALL, view->group, view->scroll);
    if (!view->items && !view->item)
        return;
    for (uint32_t i = 0; i < view->count && y <= DK_DETAIL_ROW_LAST_Y; i++) {
        const dk_detail_list_item it = item_at(view, i);
        if (it.header)
            continue;
        dk_canvas_sub_into(&line, c, 0, y, (int32_t)c->width, DK_DETAIL_NAMES_H);
        if (i == view->cursor)
            dk_scroll_text_draw_in(&line.canvas, DK_FONT_SMALL, it.name, view->scroll);
        else if (it.name)
            line.canvas.text(&line.canvas, 0, 0, it.name);
        y += DK_DETAIL_ROW_PITCH;
    }
}
