/* opened_fill: see opened_fill.h. */
#include "opened_fill.h"

#include <dk/core/text.h>
#include <dk/core/track_name.h>
#include <dk/design/screen_icons.h>

#include "knob_text.h"
#include "opened_screen.h"

#define HEADING_BYTES SNAPSHOT_LINE_BYTES

/* What the list asks for: one row at a time, so one set of texts. */
typedef struct rows_source {
    opened_snapshot *opened;
    const snapshots_calls *calls;
    const knob_rows *rows;
    knob_text text;
    char track[DK_TRACK_NAME_BYTES];
} rows_source;

static void knob_item(void *arg, uint32_t index, dk_detail_list_item *out)
{
    rows_source *source = arg;
    const int at = knob_rows_knob(source->rows, index);
    if (at < 0) {
        dk_track_name(source->track, DK_TRACK_NAME_BYTES, knob_rows_heading(source->rows, index));
        out->name = source->track;
        out->header = 1;
        return;
    }
    const knob *k = &source->opened->knobs.knobs[at];
    knob_text_of(source->calls, k, &source->text);
    dk_track_name(source->track, DK_TRACK_NAME_BYTES, k->track);
    out->name = source->text.name;
    out->value = source->text.value;
    out->left = source->track;
    out->right = source->text.value;
    out->state = source->text.state;
    out->alert = source->text.state != 0;
}

/* "3: TRACK 1", of the knob at `row`. */
static void heading_of(char out[HEADING_BYTES], const opened_snapshot *opened,
                       const knob_rows *rows, uint32_t row)
{
    char number[12];
    const int at = knob_rows_knob(rows, row);
    dk_text_utoa(number, opened->slot);
    uint32_t n = dk_text_append(out, HEADING_BYTES, 0, number);
    n = dk_text_append(out, HEADING_BYTES, n, ": ");
    if (at < 0)
        return;
    char track[DK_TRACK_NAME_BYTES];
    dk_track_name(track, DK_TRACK_NAME_BYTES, opened->knobs.knobs[at].track);
    dk_text_append(out, HEADING_BYTES, n, track);
}

/* The list of the rows of `source`, with `heading` as its room for the text above it. */
static dk_detail_list_view knob_list_view(rows_source *source, uint32_t cursor,
                                          char heading[HEADING_BYTES], const dk_scroll_text *scroll)
{
    const opened_snapshot *opened = source->opened;
    dk_detail_list_view view = {0};
    view.count = source->rows->count;
    view.cursor = cursor;
    view.item_count = source->rows->knobs;
    view.item_position = knob_rows_position(source->rows, cursor);
    view.arg = source;
    view.item = knob_item;
    heading_of(heading, opened, source->rows, cursor);
    /* the panel of the filter covers the heading: none then */
    view.group = opened->filter.open ? 0 : opened->said[0] ? opened->said : heading;
    view.narrowed = !opened->filter.open && !opened->said[0] && opened->only != 0;
    view.scroll = scroll;
    return view;
}

static dk_side_panel_view panel_of(const panel_menu *menu, dk_panel_side side,
                                   const char *const *items)
{
    dk_side_panel_view panel = {0};
    panel.side = side;
    panel.open = 1;
    panel.items = items;
    panel.count = menu->count;
    panel.selected = menu->row;
    panel.first = panel_menu_first(menu);
    return panel;
}

/* ALL and the tracks, in the texts that the caller holds. */
static void track_items(const panel_menu *filter, char names[PANEL_MENU_MAX][DK_TRACK_NAME_BYTES],
                        const char *items[PANEL_MENU_MAX])
{
    for (uint32_t i = 0; i < filter->count; i++) {
        if (filter->item[i])
            dk_track_name(names[i], DK_TRACK_NAME_BYTES, filter->item[i] - 1u);
        else
            dk_text_copy(names[i], DK_TRACK_NAME_BYTES, "ALL");
        items[i] = names[i];
    }
}

void opened_fill_draw(const dk_canvas *c, opened_snapshot *opened, const snapshots_calls *calls,
                      dk_scroll_text *scroll)
{
    static const char *const menu_items[] = {[OPENED_MENU_REMOVE] = "REMOVE"};
    char names[PANEL_MENU_MAX][DK_TRACK_NAME_BYTES], heading[HEADING_BYTES];
    const char *items[PANEL_MENU_MAX];
    opened_screen screen = {0};
    dk_side_panel_view menu, filter;
    dk_detail_list_view list;
    knob_rows preview;
    rows_source source;

    screen.scroll = scroll;
    if (opened->knobs.count) {
        source.opened = opened;
        source.calls = calls;
        source.rows = &opened->rows;
        uint32_t cursor = opened_snapshot_row(opened);
        /* the list under the filter shows the track under its cursor */
        if (opened->filter.open && opened_snapshot_shown_track(opened) != opened->only) {
            knob_rows_of(&preview, &opened->knobs, opened_snapshot_shown_track(opened));
            source.rows = &preview;
            cursor = 0;
        }
        list = knob_list_view(&source, cursor, heading, scroll);
        screen.list = &list;
    } else {
        screen.empty_words = opened->said[0]  ? opened->said
                             : opened->broken ? "CANNOT READ"
                                              : "EMPTY";
        screen.empty_hint = opened->broken ? 0 : "EDIT";
    }
    if (opened->filter.open) {
        track_items(&opened->filter, names, items);
        filter = panel_of(&opened->filter, DK_PANEL_SIDE_LEFT, items);
        screen.filter = &filter;
    }
    if (opened->menu.open) {
        menu = panel_of(&opened->menu, DK_PANEL_SIDE_RIGHT, menu_items);
        screen.menu = &menu;
    }
    const uint32_t shown = opened_screen_draw(c, &screen);
    if (shown && !opened->filter.open)
        dk_focus_list_shown(&opened->focus, opened->list, shown);
}
