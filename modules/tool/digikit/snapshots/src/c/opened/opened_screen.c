/* opened_screen: see opened_screen.h. */
#include "opened_screen.h"

#include <dk/core/text.h>
#include <dk/design/screen_icons.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/components/side_panel.h>

#include "knob_text.h"

#define TRACK_BYTES 12
#define HEADING_BYTES SNAPSHOT_LINE_BYTES

/* What the list asks for: one row at a time, so one set of texts. */
typedef struct rows_source {
    opened_snapshot *opened;
    const snapshots_calls *calls;
    const knob_rows *rows;
    knob_text text;
    char track[TRACK_BYTES];
} rows_source;

static void knob_track_name(char out[TRACK_BYTES], uint32_t track)
{
    char number[12];
    dk_text_utoa(number, track + 1u);
    dk_text_cat(out, TRACK_BYTES, "TRACK ", number);
}

static void knob_item(void *arg, uint32_t index, dk_detail_list_item *out)
{
    rows_source *source = arg;
    const int at = knob_rows_knob(source->rows, index);
    if (at < 0) {
        knob_track_name(source->track, knob_rows_heading(source->rows, index));
        out->name = source->track;
        out->header = 1;
        return;
    }
    const knob *k = &source->opened->knobs.knobs[at];
    knob_text_of(source->calls, k, &source->text);
    knob_track_name(source->track, k->track);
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
    char track[TRACK_BYTES];
    knob_track_name(track, opened->knobs.knobs[at].track);
    dk_text_append(out, HEADING_BYTES, n, track);
}

static uint32_t knobs_draw(const dk_canvas *c, rows_source *source, uint32_t cursor,
                           dk_scroll_text *scroll)
{
    const opened_snapshot *opened = source->opened;
    char heading[HEADING_BYTES];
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
    dk_detail_list_advance(c, &view, scroll);
    return dk_detail_list_draw(c, &view);
}

static void menu_panel_draw(const dk_canvas *c, const panel_menu *menu, dk_panel_side side,
                            const char *const *items)
{
    dk_side_panel_view panel = {0};
    panel.side = side;
    panel.open = 1;
    panel.items = items;
    panel.count = menu->count;
    panel.selected = menu->row;
    panel.first = panel_menu_first(menu);
    dk_side_panel_draw(c, &panel, 0);
}

static void tracks_draw(const dk_canvas *c, const panel_menu *filter)
{
    char names[PANEL_MENU_MAX][TRACK_BYTES];
    const char *items[PANEL_MENU_MAX];
    for (uint32_t i = 0; i < filter->count; i++) {
        if (filter->item[i])
            knob_track_name(names[i], filter->item[i] - 1u);
        else
            dk_text_copy(names[i], TRACK_BYTES, "ALL");
        items[i] = names[i];
    }
    menu_panel_draw(c, filter, DK_PANEL_SIDE_LEFT, items);
}

void opened_screen_draw(const dk_canvas *c, opened_snapshot *opened, const snapshots_calls *calls,
                        dk_scroll_text *scroll)
{
    if (!opened->knobs.count) {
        const char *words = opened->said[0]  ? opened->said
                            : opened->broken ? "CANNOT READ"
                                             : "EMPTY";
        dk_empty_page_draw(c, 0, words, opened->broken ? 0 : "EDIT");
        return;
    }
    /* the list under the filter shows the track under its cursor */
    knob_rows preview;
    rows_source source;
    source.opened = opened;
    source.calls = calls;
    source.rows = &opened->rows;
    uint32_t cursor = opened_snapshot_row(opened);
    if (opened->filter.open && opened_snapshot_shown_track(opened) != opened->only) {
        knob_rows_of(&preview, &opened->knobs, opened_snapshot_shown_track(opened));
        source.rows = &preview;
        cursor = 0;
    }
    const uint32_t shown = knobs_draw(c, &source, cursor, scroll);
    if (opened->filter.open)
        tracks_draw(c, &opened->filter);
    else if (shown)
        dk_focus_list_shown(&opened->focus, opened->list, shown);
    if (opened->menu.open) {
        static const char *const menu_items[] = {[OPENED_MENU_REMOVE] = "REMOVE"};
        menu_panel_draw(c, &opened->menu, DK_PANEL_SIDE_RIGHT, menu_items);
    }
}
