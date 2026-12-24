/* DRAFT, design study only: the screens of digikit/project-manager and digikit/track-manager, as they are today (`today-*`, the modules' draw code
   copied, with fixed data in place of the service calls) and as proposed (`new-*`, built from catalogue components). Not product code. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../modules/tool/digikit/project-manager/src/c/project_text.c"
#include "../../../modules/tool/digikit/track-manager/src/c/name_line.h"
#include "../../../modules/tool/digikit/track-manager/src/c/track_text.h"

/* ---- fixed data ---- */
static const uint8_t mg_project[PROJECT_NAME_BYTES] = "LIVE SET 2025";
static const char *const mg_names[16] = {
    "KICK", "SNARE",    "", "HAT CLOSED", "SUB BASS STAB 1", "",   "CHORDS", "", "PERC LOOP", "",
    "",     "VOX CHOP", "", "",           "FX RISER",        "PAD"};

/* ---- project screen, today (project_screen.c draw) ---- */
static void mg_project_today(const dk_canvas *c, int have, uint32_t status)
{
    char title[PROJECT_LINE_MAX];
    const char *exit_text = "[NO] EXIT";
    c->text(c, 4, 0, "PROJECT");
    if (have) {
        project_text_title(title, 0, mg_project);
        c->text(c, 4, 14, title);
        c->text(c, 4, 26, project_text_state(status));
        c->text(c, 4, 50, project_text_data(status));
    } else {
        c->text(c, 4, 14, project_text_none());
    }
    c->text(c, (int32_t)c->width - 4 - c->text_width(c, exit_text), (int32_t)c->height - 7,
            exit_text);
}

/* ---- project screen, proposal A: title bar and label/value rows, as the INFO page ---- */
static void mg_row(const dk_canvas *c, uint32_t line, const char *label, const char *value,
                   int32_t labels)
{
    const dk_column_spec spec[2] = {{label && value ? DK_COLUMN_FIXED : DK_COLUMN_FLEX,
                                     value ? labels : 0, value ? DK_BROWSER_TAG_GAP : 0},
                                    {DK_COLUMN_FLEX, 0, 0}};
    const dk_column_cell cell[2] = {{label, DK_ALIGN_LEFT}, {value, DK_ALIGN_LEFT}};
    const dk_column_row_view view = {0, value ? 2u : 1u, spec, cell};
    const dk_sub_canvas row =
        dk_canvas_sub(c, 0, DK_STRIP_TITLE_H + (int32_t)line * DK_LIST_COMPACT_PITCH,
                      (int32_t)c->width, DK_LIST_COMPACT_PITCH);
    dk_column_row_draw(&row.canvas, &view, 0, 0, 0);
}

static void mg_project_rows(const dk_canvas *c, int have, uint32_t status)
{
    const dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_STRIP_TITLE_H);
    char title[PROJECT_LINE_MAX];
    const int32_t labels = c->text_width(c, "STATE");
    dk_title_bar_draw(&top.canvas, "PROJECT", 0);
    if (!have) {
        mg_row(c, 0, project_text_none(), 0, 0);
        return;
    }
    project_text_title(title, 0, mg_project);
    title[3] = 0;
    mg_row(c, 0, "SLOT", title, labels);
    mg_row(c, 1, "NAME", (const char *)mg_project, labels);
    mg_row(c, 2, "STATE", project_text_state(status), labels);
    if (project_text_data(status)[0])
        mg_row(c, 3, project_text_data(status), 0, 0);
}

/* ---- project screen, proposal B: title bar, the name large, the state in the hint strip ---- */
static void mg_project_card(const dk_canvas *c, int have, uint32_t status)
{
    dk_sub_canvas top, body, foot;
    char title[PROJECT_LINE_MAX];
    dk_layout_strips(c, &top, &body, &foot);
    dk_title_bar_draw(&top.canvas, "PROJECT", 0);
    if (!have) {
        body.canvas.text(
            &body.canvas,
            (body.canvas.width - body.canvas.text_width(&body.canvas, project_text_none())) / 2, 20,
            project_text_none());
        return;
    }
    project_text_title(title, 0, mg_project);
    title[3] = 0;
    body.canvas.text(&body.canvas, 4, 6, title);
    name_line_draw(&body.canvas, 4, 16, (int32_t)c->width - 8, (const char *)mg_project);
    body.canvas.text(&body.canvas, 4, 37, project_text_data(status));
    dk_hint_strip_draw(&foot.canvas, project_text_state(status), 0);
}

/* ---- track manager, today (manager_screen.c draw) ---- */
static void mg_tracks_today(const dk_canvas *c, uint32_t count, uint32_t cursor)
{
    c->text(c, 4, 0, "TRACK MANAGER");
    for (uint32_t t = 0; t < count; t++) {
        char number[3];
        track_text_number(number, t);
        int32_t x = 4 + (int32_t)(t % 8) * 14;
        int32_t y = 11 + (int32_t)(t / 8) * 9;
        c->text(c, x, y, number);
        int32_t w = c->text_width(c, number);
        if (mg_names[t][0])
            c->fill_rect(c, x, y + 7, x + w - 1, y + 7, 1);
        if (t == cursor)
            c->invert_rect(c, x - 1, y - 1, x + w, y + 6);
    }
    char label[9];
    track_text_label(label, cursor);
    int32_t keys_y = (int32_t)c->height - 7;
    int32_t name_y = keys_y - 4 - NAME_LINE_H_ROWS;
    c->text(c, 4, name_y - 1 - 6, label);
    name_line_draw(c, 4, name_y, (int32_t)c->width - 8, mg_names[cursor]);
    c->text(c, 4, keys_y, "[YES] RENAME");
    c->text(c, (int32_t)c->width - 4 - c->text_width(c, "[NO] EXIT"), keys_y, "[NO] EXIT");
}

/* the one thing the track cell lacks: a mark for a named track (drawn here by hand, to show it) */
static void mg_mark(const dk_canvas *c, int32_t x, int32_t y)
{
    c->invert_rect(c, x + 4, y + 10, x + 8, y + 10);
}

static void mg_cells(dk_track_cell cells[16], uint32_t count, uint32_t cursor)
{
    for (uint32_t k = 0; k < 16; k++) {
        cells[k].label = 0;
        cells[k].state = k >= count    ? DK_TRACK_CELL_EMPTY
                         : k == cursor ? DK_TRACK_CELL_ON
                                       : DK_TRACK_CELL_OFF;
    }
}

/* "05  NAME", or "TRACK 05" for a track with no name */
static void mg_line(char out[32], uint32_t track)
{
    char number[3];
    if (!mg_names[track][0]) {
        track_text_label(out, track);
        return;
    }
    track_text_number(number, track);
    dk_text_cat(out, 32, number, "  ");
    dk_text_cat(out, 32, out, mg_names[track]);
}

/* ---- track manager, proposal A: the stock track grid screen ---- */
static void mg_tracks_grid(const dk_canvas *c, uint32_t count, uint32_t cursor)
{
    dk_track_cell cells[16];
    char line[32];
    const dk_track_grid_style style = dk_track_grid_style_stock();
    mg_line(line, cursor);
    mg_cells(cells, count, cursor);
    const dk_track_grid screen = {"TRACK MANAGER", line, cells, 16, 0, 0, 0};
    dk_track_grid_draw(c, &screen, &style);
    for (uint32_t t = 0; t < count; t++)
        if (mg_names[t][0])
            mg_mark(c, style.x + dk_layout_grid_x(&style.grid, t % 8),
                    style.y + (int32_t)(t / 8) * style.grid.pitch_y);
}

/* ---- track manager, proposal B: the stock cells with the name large, as today ---- */
static void mg_tracks_large(const dk_canvas *c, uint32_t count, uint32_t cursor)
{
    dk_track_cell cells[16];
    const dk_track_grid_style style = dk_track_grid_style_stock();
    const dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_STRIP_TITLE_H);
    const dk_sub_canvas area = dk_canvas_sub(c, style.x, 10, (int32_t)c->width - style.x, 29);
    char label[9];
    dk_title_bar_draw(&top.canvas, "TRACK MANAGER", 0);
    mg_cells(cells, count, cursor);
    for (uint32_t t = 0; t < 16; t++) {
        const dk_sub_canvas box = dk_layout_grid_cell(&area.canvas, &style.grid, t);
        char number[4];
        if (cells[t].state != DK_TRACK_CELL_EMPTY)
            cells[t].label = dk_track_cell_number(t, number);
        dk_track_cell_draw(&box.canvas, &cells[t], 0);
        if (t < count && mg_names[t][0])
            mg_mark(&box.canvas, 0, 0);
    }
    track_text_label(label, cursor);
    c->text(c, style.x, 41, label);
    name_line_draw(c, style.x, 48, (int32_t)c->width - 2 * style.x, mg_names[cursor]);
}

/* ---- track manager, proposal C: one row per track on the list component ---- */
static void mg_tracks_list(const dk_canvas *c, uint32_t count, uint32_t cursor)
{
    static char numbers[16][3];
    dk_browser_item items[16];
    const dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_STRIP_TITLE_H);
    const dk_sub_canvas list = dk_canvas_sub(c, 0, DK_STRIP_TITLE_H, (int32_t)c->width,
                                             (int32_t)c->height - DK_STRIP_TITLE_H);
    for (uint32_t t = 0; t < count; t++) {
        track_text_number(numbers[t], t);
        items[t] = dk_browser_item_make(numbers[t], mg_names[t][0] ? mg_names[t] : "-", 0, 0, 0);
    }
    dk_browser_view view = dk_browser_view_make(items, count);
    view.cursor = cursor;
    dk_title_bar_draw(&top.canvas, "TRACK MANAGER", 0);
    dk_browser_list_draw(&list.canvas, &view, 0);
}

/* ---- the hint over a stock screen (the screen under it is a stand-in, not a stock picture) ---- */
static void mg_under(const dk_canvas *c)
{
    const dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&top.canvas, "(STOCK SCREEN)", 0);
    for (int32_t i = 0; i < 8; i++) {
        const int32_t x = 4 + (i % 4) * 31, y = 12 + (i / 4) * 27;
        c->frame_rect(c, x, y, x + 26, y + 17, 1);
        c->text(c, x + 6, y + 19, "ENC");
    }
}

static void mg_hint_today(const dk_canvas *c, uint32_t track)
{
    char label[9];
    const int32_t height = 3 + 6 + 2 + NAME_LINE_H_ROWS + 3;
    int32_t x0 = 4, x1 = (int32_t)c->width - 5, y1 = (int32_t)c->height - 5, y0 = y1 - height + 1;
    mg_under(c);
    track_text_label(label, track);
    c->fill_rect(c, x0, y0, x1, y1, 0);
    c->frame_rect(c, x0, y0, x1, y1, 1);
    c->text(c, x0 + 4, y0 + 3, label);
    name_line_draw(c, x0 + 4, y0 + 3 + 6 + 2, x1 - x0 + 1 - 8, mg_names[track]);
}

/* proposal A: a framed box with a title bar */
static void mg_hint_box(const dk_canvas *c, uint32_t track)
{
    char label[9];
    const int32_t height = DK_STRIP_TITLE_H + NAME_LINE_H_ROWS + 4;
    const dk_sub_canvas box = dk_layout_inset(c, 4, (int32_t)c->height - 4 - height, 4, 4);
    const int32_t w = (int32_t)box.canvas.width, h = (int32_t)box.canvas.height;
    mg_under(c);
    track_text_label(label, track);
    box.canvas.fill_rect(&box.canvas, 0, 0, w - 1, h - 1, 0);
    box.canvas.frame_rect(&box.canvas, 0, 0, w - 1, h - 1, 1);
    const dk_sub_canvas top = dk_canvas_sub(&box.canvas, 0, 0, w, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&top.canvas, label, 0);
    name_line_draw(&box.canvas, 4, DK_STRIP_TITLE_H + 2, w - 8, mg_names[track]);
}

/* proposal B: the hint strip component at the foot */
static void mg_hint_strip_line(const dk_canvas *c, uint32_t track)
{
    char line[32];
    const dk_sub_canvas foot =
        dk_layout_place(c, (int32_t)c->width, DK_STRIP_HINT_H, DK_ALIGN_LEFT, DK_ALIGN_BOTTOM);
    mg_under(c);
    mg_line(line, track);
    dk_hint_strip_draw(&foot.canvas, line, 0);
}

static void mg_s_mgp_today_saved(const dk_canvas *c)
{
    mg_project_today(c, 1, 1u);
}
static void mg_s_mgp_rows_saved(const dk_canvas *c)
{
    mg_project_rows(c, 1, 1u);
}
static void mg_s_mgp_card_saved(const dk_canvas *c)
{
    mg_project_card(c, 1, 1u);
}
static void mg_s_mgp_today_changed(const dk_canvas *c)
{
    mg_project_today(c, 1, 3u);
}
static void mg_s_mgp_rows_changed(const dk_canvas *c)
{
    mg_project_rows(c, 1, 3u);
}
static void mg_s_mgp_card_changed(const dk_canvas *c)
{
    mg_project_card(c, 1, 3u);
}
static void mg_s_mgp_today_busy(const dk_canvas *c)
{
    mg_project_today(c, 1, 5u);
}
static void mg_s_mgp_rows_busy(const dk_canvas *c)
{
    mg_project_rows(c, 1, 5u);
}
static void mg_s_mgp_card_busy(const dk_canvas *c)
{
    mg_project_card(c, 1, 5u);
}
static void mg_s_mgp_today_ignored(const dk_canvas *c)
{
    mg_project_today(c, 1, 9u);
}
static void mg_s_mgp_rows_ignored(const dk_canvas *c)
{
    mg_project_rows(c, 1, 9u);
}
static void mg_s_mgp_card_ignored(const dk_canvas *c)
{
    mg_project_card(c, 1, 9u);
}
static void mg_s_mgp_today_nodata(const dk_canvas *c)
{
    mg_project_today(c, 1, 0u);
}
static void mg_s_mgp_rows_nodata(const dk_canvas *c)
{
    mg_project_rows(c, 1, 0u);
}
static void mg_s_mgp_card_nodata(const dk_canvas *c)
{
    mg_project_card(c, 1, 0u);
}
static void mg_s_mgp_today_none(const dk_canvas *c)
{
    mg_project_today(c, 0, 0u);
}
static void mg_s_mgp_rows_none(const dk_canvas *c)
{
    mg_project_rows(c, 0, 0u);
}
static void mg_s_mgp_card_none(const dk_canvas *c)
{
    mg_project_card(c, 0, 0u);
}
static void mg_s_mgt_today_first_16(const dk_canvas *c)
{
    mg_tracks_today(c, 16, 0);
}
static void mg_s_mgt_grid_first_16(const dk_canvas *c)
{
    mg_tracks_grid(c, 16, 0);
}
static void mg_s_mgt_large_first_16(const dk_canvas *c)
{
    mg_tracks_large(c, 16, 0);
}
static void mg_s_mgt_list_first_16(const dk_canvas *c)
{
    mg_tracks_list(c, 16, 0);
}
static void mg_s_mgt_today_unnamed_16(const dk_canvas *c)
{
    mg_tracks_today(c, 16, 2);
}
static void mg_s_mgt_grid_unnamed_16(const dk_canvas *c)
{
    mg_tracks_grid(c, 16, 2);
}
static void mg_s_mgt_large_unnamed_16(const dk_canvas *c)
{
    mg_tracks_large(c, 16, 2);
}
static void mg_s_mgt_list_unnamed_16(const dk_canvas *c)
{
    mg_tracks_list(c, 16, 2);
}
static void mg_s_mgt_today_long_16(const dk_canvas *c)
{
    mg_tracks_today(c, 16, 4);
}
static void mg_s_mgt_grid_long_16(const dk_canvas *c)
{
    mg_tracks_grid(c, 16, 4);
}
static void mg_s_mgt_large_long_16(const dk_canvas *c)
{
    mg_tracks_large(c, 16, 4);
}
static void mg_s_mgt_list_long_16(const dk_canvas *c)
{
    mg_tracks_list(c, 16, 4);
}
static void mg_s_mgt_today_last_16(const dk_canvas *c)
{
    mg_tracks_today(c, 16, 15);
}
static void mg_s_mgt_grid_last_16(const dk_canvas *c)
{
    mg_tracks_grid(c, 16, 15);
}
static void mg_s_mgt_large_last_16(const dk_canvas *c)
{
    mg_tracks_large(c, 16, 15);
}
static void mg_s_mgt_list_last_16(const dk_canvas *c)
{
    mg_tracks_list(c, 16, 15);
}
static void mg_s_mgt_today_first_12(const dk_canvas *c)
{
    mg_tracks_today(c, 12, 0);
}
static void mg_s_mgt_grid_first_12(const dk_canvas *c)
{
    mg_tracks_grid(c, 12, 0);
}
static void mg_s_mgt_large_first_12(const dk_canvas *c)
{
    mg_tracks_large(c, 12, 0);
}
static void mg_s_mgt_list_first_12(const dk_canvas *c)
{
    mg_tracks_list(c, 12, 0);
}
static void mg_s_mgt_today_unnamed_12(const dk_canvas *c)
{
    mg_tracks_today(c, 12, 2);
}
static void mg_s_mgt_grid_unnamed_12(const dk_canvas *c)
{
    mg_tracks_grid(c, 12, 2);
}
static void mg_s_mgt_large_unnamed_12(const dk_canvas *c)
{
    mg_tracks_large(c, 12, 2);
}
static void mg_s_mgt_list_unnamed_12(const dk_canvas *c)
{
    mg_tracks_list(c, 12, 2);
}
static void mg_s_mgt_today_long_12(const dk_canvas *c)
{
    mg_tracks_today(c, 12, 4);
}
static void mg_s_mgt_grid_long_12(const dk_canvas *c)
{
    mg_tracks_grid(c, 12, 4);
}
static void mg_s_mgt_large_long_12(const dk_canvas *c)
{
    mg_tracks_large(c, 12, 4);
}
static void mg_s_mgt_list_long_12(const dk_canvas *c)
{
    mg_tracks_list(c, 12, 4);
}
static void mg_s_mgt_today_last_12(const dk_canvas *c)
{
    mg_tracks_today(c, 12, 11);
}
static void mg_s_mgt_grid_last_12(const dk_canvas *c)
{
    mg_tracks_grid(c, 12, 11);
}
static void mg_s_mgt_large_last_12(const dk_canvas *c)
{
    mg_tracks_large(c, 12, 11);
}
static void mg_s_mgt_list_last_12(const dk_canvas *c)
{
    mg_tracks_list(c, 12, 11);
}
static void mg_s_mgh_today_named(const dk_canvas *c)
{
    mg_hint_today(c, 0);
}
static void mg_s_mgh_box_named(const dk_canvas *c)
{
    mg_hint_box(c, 0);
}
static void mg_s_mgh_strip_named(const dk_canvas *c)
{
    mg_hint_strip_line(c, 0);
}
static void mg_s_mgh_today_unnamed(const dk_canvas *c)
{
    mg_hint_today(c, 2);
}
static void mg_s_mgh_box_unnamed(const dk_canvas *c)
{
    mg_hint_box(c, 2);
}
static void mg_s_mgh_strip_unnamed(const dk_canvas *c)
{
    mg_hint_strip_line(c, 2);
}
static void mg_s_mgh_today_long(const dk_canvas *c)
{
    mg_hint_today(c, 4);
}
static void mg_s_mgh_box_long(const dk_canvas *c)
{
    mg_hint_box(c, 4);
}
static void mg_s_mgh_strip_long(const dk_canvas *c)
{
    mg_hint_strip_line(c, 4);
}

static const dk_story mg_stories[] = {
    {"mgp-today-saved", mg_s_mgp_today_saved, 0, "draft: mgp-today-saved", DK_STORY_SCREEN},
    {"mgp-rows-saved", mg_s_mgp_rows_saved, 0, "draft: mgp-rows-saved", DK_STORY_SCREEN},
    {"mgp-card-saved", mg_s_mgp_card_saved, 0, "draft: mgp-card-saved", DK_STORY_SCREEN},
    {"mgp-today-changed", mg_s_mgp_today_changed, 0, "draft: mgp-today-changed", DK_STORY_SCREEN},
    {"mgp-rows-changed", mg_s_mgp_rows_changed, 0, "draft: mgp-rows-changed", DK_STORY_SCREEN},
    {"mgp-card-changed", mg_s_mgp_card_changed, 0, "draft: mgp-card-changed", DK_STORY_SCREEN},
    {"mgp-today-busy", mg_s_mgp_today_busy, 0, "draft: mgp-today-busy", DK_STORY_SCREEN},
    {"mgp-rows-busy", mg_s_mgp_rows_busy, 0, "draft: mgp-rows-busy", DK_STORY_SCREEN},
    {"mgp-card-busy", mg_s_mgp_card_busy, 0, "draft: mgp-card-busy", DK_STORY_SCREEN},
    {"mgp-today-ignored", mg_s_mgp_today_ignored, 0, "draft: mgp-today-ignored", DK_STORY_SCREEN},
    {"mgp-rows-ignored", mg_s_mgp_rows_ignored, 0, "draft: mgp-rows-ignored", DK_STORY_SCREEN},
    {"mgp-card-ignored", mg_s_mgp_card_ignored, 0, "draft: mgp-card-ignored", DK_STORY_SCREEN},
    {"mgp-today-nodata", mg_s_mgp_today_nodata, 0, "draft: mgp-today-nodata", DK_STORY_SCREEN},
    {"mgp-rows-nodata", mg_s_mgp_rows_nodata, 0, "draft: mgp-rows-nodata", DK_STORY_SCREEN},
    {"mgp-card-nodata", mg_s_mgp_card_nodata, 0, "draft: mgp-card-nodata", DK_STORY_SCREEN},
    {"mgp-today-none", mg_s_mgp_today_none, 0, "draft: mgp-today-none", DK_STORY_SCREEN},
    {"mgp-rows-none", mg_s_mgp_rows_none, 0, "draft: mgp-rows-none", DK_STORY_SCREEN},
    {"mgp-card-none", mg_s_mgp_card_none, 0, "draft: mgp-card-none", DK_STORY_SCREEN},
    {"mgt-today-first-16", mg_s_mgt_today_first_16, 0, "draft: mgt-today-first-16",
     DK_STORY_SCREEN},
    {"mgt-grid-first-16", mg_s_mgt_grid_first_16, 0, "draft: mgt-grid-first-16", DK_STORY_SCREEN},
    {"mgt-large-first-16", mg_s_mgt_large_first_16, 0, "draft: mgt-large-first-16",
     DK_STORY_SCREEN},
    {"mgt-list-first-16", mg_s_mgt_list_first_16, 0, "draft: mgt-list-first-16", DK_STORY_SCREEN},
    {"mgt-today-unnamed-16", mg_s_mgt_today_unnamed_16, 0, "draft: mgt-today-unnamed-16",
     DK_STORY_SCREEN},
    {"mgt-grid-unnamed-16", mg_s_mgt_grid_unnamed_16, 0, "draft: mgt-grid-unnamed-16",
     DK_STORY_SCREEN},
    {"mgt-large-unnamed-16", mg_s_mgt_large_unnamed_16, 0, "draft: mgt-large-unnamed-16",
     DK_STORY_SCREEN},
    {"mgt-list-unnamed-16", mg_s_mgt_list_unnamed_16, 0, "draft: mgt-list-unnamed-16",
     DK_STORY_SCREEN},
    {"mgt-today-long-16", mg_s_mgt_today_long_16, 0, "draft: mgt-today-long-16", DK_STORY_SCREEN},
    {"mgt-grid-long-16", mg_s_mgt_grid_long_16, 0, "draft: mgt-grid-long-16", DK_STORY_SCREEN},
    {"mgt-large-long-16", mg_s_mgt_large_long_16, 0, "draft: mgt-large-long-16", DK_STORY_SCREEN},
    {"mgt-list-long-16", mg_s_mgt_list_long_16, 0, "draft: mgt-list-long-16", DK_STORY_SCREEN},
    {"mgt-today-last-16", mg_s_mgt_today_last_16, 0, "draft: mgt-today-last-16", DK_STORY_SCREEN},
    {"mgt-grid-last-16", mg_s_mgt_grid_last_16, 0, "draft: mgt-grid-last-16", DK_STORY_SCREEN},
    {"mgt-large-last-16", mg_s_mgt_large_last_16, 0, "draft: mgt-large-last-16", DK_STORY_SCREEN},
    {"mgt-list-last-16", mg_s_mgt_list_last_16, 0, "draft: mgt-list-last-16", DK_STORY_SCREEN},
    {"mgt-today-first-12", mg_s_mgt_today_first_12, 0, "draft: mgt-today-first-12",
     DK_STORY_SCREEN},
    {"mgt-grid-first-12", mg_s_mgt_grid_first_12, 0, "draft: mgt-grid-first-12", DK_STORY_SCREEN},
    {"mgt-large-first-12", mg_s_mgt_large_first_12, 0, "draft: mgt-large-first-12",
     DK_STORY_SCREEN},
    {"mgt-list-first-12", mg_s_mgt_list_first_12, 0, "draft: mgt-list-first-12", DK_STORY_SCREEN},
    {"mgt-today-unnamed-12", mg_s_mgt_today_unnamed_12, 0, "draft: mgt-today-unnamed-12",
     DK_STORY_SCREEN},
    {"mgt-grid-unnamed-12", mg_s_mgt_grid_unnamed_12, 0, "draft: mgt-grid-unnamed-12",
     DK_STORY_SCREEN},
    {"mgt-large-unnamed-12", mg_s_mgt_large_unnamed_12, 0, "draft: mgt-large-unnamed-12",
     DK_STORY_SCREEN},
    {"mgt-list-unnamed-12", mg_s_mgt_list_unnamed_12, 0, "draft: mgt-list-unnamed-12",
     DK_STORY_SCREEN},
    {"mgt-today-long-12", mg_s_mgt_today_long_12, 0, "draft: mgt-today-long-12", DK_STORY_SCREEN},
    {"mgt-grid-long-12", mg_s_mgt_grid_long_12, 0, "draft: mgt-grid-long-12", DK_STORY_SCREEN},
    {"mgt-large-long-12", mg_s_mgt_large_long_12, 0, "draft: mgt-large-long-12", DK_STORY_SCREEN},
    {"mgt-list-long-12", mg_s_mgt_list_long_12, 0, "draft: mgt-list-long-12", DK_STORY_SCREEN},
    {"mgt-today-last-12", mg_s_mgt_today_last_12, 0, "draft: mgt-today-last-12", DK_STORY_SCREEN},
    {"mgt-grid-last-12", mg_s_mgt_grid_last_12, 0, "draft: mgt-grid-last-12", DK_STORY_SCREEN},
    {"mgt-large-last-12", mg_s_mgt_large_last_12, 0, "draft: mgt-large-last-12", DK_STORY_SCREEN},
    {"mgt-list-last-12", mg_s_mgt_list_last_12, 0, "draft: mgt-list-last-12", DK_STORY_SCREEN},
    {"mgh-today-named", mg_s_mgh_today_named, 0, "draft: mgh-today-named", DK_STORY_SCREEN},
    {"mgh-box-named", mg_s_mgh_box_named, 0, "draft: mgh-box-named", DK_STORY_SCREEN},
    {"mgh-strip-named", mg_s_mgh_strip_named, 0, "draft: mgh-strip-named", DK_STORY_SCREEN},
    {"mgh-today-unnamed", mg_s_mgh_today_unnamed, 0, "draft: mgh-today-unnamed", DK_STORY_SCREEN},
    {"mgh-box-unnamed", mg_s_mgh_box_unnamed, 0, "draft: mgh-box-unnamed", DK_STORY_SCREEN},
    {"mgh-strip-unnamed", mg_s_mgh_strip_unnamed, 0, "draft: mgh-strip-unnamed", DK_STORY_SCREEN},
    {"mgh-today-long", mg_s_mgh_today_long, 0, "draft: mgh-today-long", DK_STORY_SCREEN},
    {"mgh-box-long", mg_s_mgh_box_long, 0, "draft: mgh-box-long", DK_STORY_SCREEN},
    {"mgh-strip-long", mg_s_mgh_strip_long, 0, "draft: mgh-strip-long", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_managers(unsigned *count)
{
    *count = (unsigned)(sizeof mg_stories / sizeof mg_stories[0]);
    return mg_stories;
}
