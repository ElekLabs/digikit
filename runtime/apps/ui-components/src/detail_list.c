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

static uint32_t cursor_of(const dk_detail_list_view *v)
{
    return v->cursor < v->count ? v->cursor : v->count - 1;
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

static dk_sub_canvas block_box(const dk_canvas *c, const dk_detail_list_item *it)
{
    return dk_canvas_sub(c, DK_DETAIL_BLOCK_X, DK_DETAIL_BLOCK_Y, DK_DETAIL_BLOCK_W,
                         it->state ? DK_DETAIL_BLOCK_STATE_H : DK_DETAIL_BLOCK_H);
}

/* The opened row; returns the top row of the first one-line row below it. */
static int32_t opened(const dk_canvas *c, const dk_detail_list_view *v,
                      const dk_detail_list_item *it)
{
    dk_sub_canvas box = block_box(c, it);
    dk_selection_block_detail detail = {0};
    detail.left = it->left ? it->left : it->value;
    detail.chord = it->chord;
    detail.right = it->right;
    detail.state = it->state;
    detail.signal = v->signal;
    detail.device = v->device;
    dk_selection_block_detail_draw(&box.canvas, &detail, it->name, v->scroll);
    return DK_DETAIL_BLOCK_Y + (int32_t)box.canvas.height + DK_DETAIL_ROW_GAP;
}

/* A one-line row with its top at `y`: the name, and the value or the keys at the right when they fit beside it. */
static void closed(const dk_canvas *c, const dk_detail_list_view *v, const dk_detail_list_item *it,
                   int32_t y)
{
    dk_sub_canvas name =
        dk_canvas_sub(c, DK_DETAIL_ROW_X, y, DK_DETAIL_ROW_RIGHT - DK_DETAIL_ROW_X, 7);
    int32_t width, at;
    if (it->name)
        name.canvas.text(&name.canvas, 0, 0, it->name);
    width = it->value ? c->text_width(c, it->value)
                      : dk_key_caps_width(c, &it->chord, v->device, DK_KEY_CAPS_SMALL);
    if ((it->name ? c->text_width(c, it->name) : 0) + DK_DETAIL_VALUE_GAP + width >
        DK_DETAIL_ROW_RIGHT - DK_DETAIL_ROW_X - 1)
        return;
    at = DK_DETAIL_ROW_RIGHT - width;
    if (it->value) {
        c->text(c, at, y, it->value);
    } else if (width) {
        dk_sub_canvas caps =
            dk_canvas_sub(c, at, y - DK_KEY_CAPS_SMALL_TEXT_Y, width, DK_KEY_CAPS_SMALL_H);
        dk_key_caps_draw(&caps.canvas, &it->chord, v->device, DK_KEY_CAPS_SMALL);
    }
    if (it->alert)
        c->text(c, at - DK_DETAIL_ALERT_X, y, "!");
}

/* The scroll bar counts items: the headings are no place of the cursor. */
static void scroll_bar(const dk_canvas *c, const dk_detail_list_view *v, uint32_t cursor,
                       uint32_t holds)
{
    dk_scrollbar_style style = dk_scrollbar_style_stock_narrow();
    dk_sub_canvas bar = dk_canvas_sub(c, DK_DETAIL_SCROLL_X, DK_DETAIL_BLOCK_Y, DK_DETAIL_SCROLL_W,
                                      DK_DETAIL_SCROLL_H);
    uint32_t total = 0, offset = 0;
    for (uint32_t i = 0; i < v->count; i++) {
        if (item_at(v, i).header)
            continue;
        offset += i < cursor;
        total++;
    }
    style.width = DK_DETAIL_SCROLL_W;
    dk_scrollbar_draw(&bar.canvas, offset, holds, total, &style);
}

uint32_t dk_detail_list_draw(const dk_canvas *c, const dk_detail_list_view *view)
{
    /* the items that the box holds: the opened row without a state line, and the rows below it */
    const uint32_t holds =
        2 + (DK_DETAIL_ROW_LAST_Y - DK_DETAIL_BLOCK_Y - DK_DETAIL_BLOCK_H - DK_DETAIL_ROW_GAP) /
                DK_DETAIL_ROW_PITCH;
    dk_detail_list_item it;
    uint32_t cursor;
    int32_t y;
    if (!c || !view || !c->fill_rect || !c->text || !c->text_width)
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    heading(c, view);
    if (!view->count || (!view->items && !view->item))
        return 0;
    cursor = cursor_of(view);
    it = item_at(view, cursor);
    y = opened(c, view, &it);
    for (uint32_t i = cursor + 1; i < view->count && y <= DK_DETAIL_ROW_LAST_Y; i++) {
        it = item_at(view, i);
        if (it.header) {
            /* a heading only where its first row fits under it */
            y += DK_DETAIL_GROUP_GAP;
            if (y + DK_DETAIL_ROW_PITCH > DK_DETAIL_ROW_LAST_Y)
                break;
            if (it.name)
                c->text(c, DK_DETAIL_GROUP_X, y, it.name);
        } else {
            closed(c, view, &it, y);
        }
        y += DK_DETAIL_ROW_PITCH;
    }
    scroll_bar(c, view, cursor, holds);
    if (view->hint) {
        /* the hint takes the bottom rows of the list */
        dk_sub_canvas line =
            dk_canvas_sub(c, 0, DK_DETAIL_HINT_Y, (int32_t)c->width, DK_EMPTY_PAGE_HINT_H);
        c->fill_rect(c, 0, DK_DETAIL_HINT_CLEAR_Y, DK_DETAIL_BLOCK_X + DK_DETAIL_BLOCK_W,
                     (int32_t)c->height - 1, 0);
        dk_empty_page_hint_draw(&line.canvas, view->hint);
    }
    return holds;
}

void dk_detail_list_advance(const dk_canvas *c, const dk_detail_list_view *view,
                            dk_scroll_text *state)
{
    dk_detail_list_item it;
    dk_sub_canvas box;
    if (!c || !view || !state || !view->count || (!view->items && !view->item))
        return;
    it = item_at(view, cursor_of(view));
    box = block_box(c, &it);
    dk_selection_block_detail_advance(&box.canvas, it.name, state);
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
    line = dk_canvas_sub(c, 0, DK_DETAIL_NAMES_TITLE_Y, (int32_t)c->width, DK_DETAIL_NAMES_H);
    dk_scroll_text_draw_in(&line.canvas, DK_FONT_SMALL, view->group, view->scroll);
    if (!view->items && !view->item)
        return;
    for (uint32_t i = 0; i < view->count && y <= DK_DETAIL_ROW_LAST_Y; i++) {
        const dk_detail_list_item it = item_at(view, i);
        if (it.header)
            continue;
        line = dk_canvas_sub(c, 0, y, (int32_t)c->width, DK_DETAIL_NAMES_H);
        if (i == view->cursor)
            dk_scroll_text_draw_in(&line.canvas, DK_FONT_SMALL, it.name, view->scroll);
        else if (it.name)
            line.canvas.text(&line.canvas, 0, 0, it.name);
        y += DK_DETAIL_ROW_PITCH;
    }
}
