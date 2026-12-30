/* A fake of the list of a focus for the host drivers of module pages, as far as such a page uses it: a cursor over `rows->count` rows that stops at the ends and does not
 * stop on a heading, with the arrows, YES, NO and LEFT and RIGHT as the device's list reports them: the release of YES or NO counts only when the list took its press.
 * The window, the knob and the FUNC move are the device's own (packages/dkcontrols and runtime/core/focus test them). */
#include <dk/shared/keys.h>
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>
#include <string.h>

void dk_focus_init_sized(dk_focus *focus, dk_ui_view *view, uint32_t size)
{
    memset(focus, 0, size);
    focus->size = (uint16_t)size;
    focus->view = view;
}

dk_component dk_focus_add_list(dk_focus *focus)
{
    (void)focus;
    return 0;
}

static int is_heading(const struct dk_browser_view *rows, uint32_t row)
{
    dk_browser_item item = {0};
    if (rows->item)
        rows->item(rows->arg, row, &item);
    return item.header;
}

/* The row nearest to `from` in the direction `step` that is no heading; `from` when there is none. */
static uint32_t next_row(const struct dk_browser_view *rows, uint32_t from, int step)
{
    for (uint32_t row = from + step; row < rows->count; row += step)
        if (!is_heading(rows, row))
            return row;
    return from;
}

uint32_t dk_focus_list_selected(dk_focus *focus, dk_component list,
                                const struct dk_browser_view *rows)
{
    (void)list;
    if (focus->words[0] >= rows->count)
        focus->words[0] = rows->count ? rows->count - 1 : 0;
    if (rows->count && is_heading(rows, focus->words[0])) {
        const uint32_t below = next_row(rows, focus->words[0], 1);
        focus->words[0] = below != focus->words[0] ? below : next_row(rows, focus->words[0], -1);
    }
    return focus->words[0];
}

void dk_focus_list_select(dk_focus *focus, dk_component list, const struct dk_browser_view *rows,
                          uint32_t row)
{
    focus->words[0] = row;
    dk_focus_list_selected(focus, list, rows);
}

void dk_focus_route(dk_focus *focus, const dk_input_event *e, const dk_focus_sources *sources,
                    dk_route *out)
{
    const uint32_t count = sources->rows->count;
    const int down = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    const int tap = !down && (e->flags & DK_INPUT_FLAG_TAP);
    const uint32_t key = e->control;
    memset(out, 0, sizeof *out);
    uint32_t at = dk_focus_list_selected(focus, 0, sources->rows);
    const int acts = key == DK_KEY_UP || key == DK_KEY_DOWN || key == DK_KEY_LEFT ||
                     key == DK_KEY_RIGHT || key == DK_KEY_NO || (key == DK_KEY_YES && count);
    if (e->kind != DK_INPUT_KEY || !acts)
        return;
    /* words[1]: the key whose press the list took */
    if (tap && (key == DK_KEY_YES || key == DK_KEY_NO)) {
        if (focus->words[1] != key)
            return;
        focus->words[1] = 0;
    }
    if (down)
        focus->words[1] = key;
    out->handled = 1;
    out->action = DK_FOCUS_LIST_CONSUMED;
    if ((key == DK_KEY_UP || key == DK_KEY_DOWN) && down) {
        const uint32_t to = count ? next_row(sources->rows, at, key == DK_KEY_UP ? -1 : 1) : at;
        if (to != at) {
            focus->words[0] = to;
            out->action = DK_FOCUS_LIST_MOVED;
        }
    } else if ((key == DK_KEY_LEFT || key == DK_KEY_RIGHT) && down) {
        out->action = DK_FOCUS_LIST_ADJUSTED;
        out->arg0 = key == DK_KEY_LEFT ? -1 : 1;
    } else if (key == DK_KEY_YES && tap) {
        out->action = DK_FOCUS_LIST_PICKED;
        out->arg0 = (int32_t)at;
    } else if (key == DK_KEY_NO && tap) {
        out->action = DK_FOCUS_LIST_BACK;
    }
}
