/* menu_screen.h: the screens of the DIGIKIT menu redesign draft (docs: the Menu redesign scenarios), composed only from the design system. Shared by menu_current.c and menu_proposed.c;
   a story draws on the whole screen (DK_STORY_SCREEN). The look is the stock compact popup menu (finding 203 section 3, finding 207 section 1): a title bar, 7 rows of pitch 8, a scroll bar
   when the list is longer, side panels over the list. Fixture data only: nothing is read from a device. */
#ifndef DK_STORIES_MENU_SCREEN_H
#define DK_STORIES_MENU_SCREEN_H
#include <dk/ui.h>
#include "../story.h"

enum {
    MENU_NO_SELECTION = 0xffffu, /* a text page: no highlighted row */
    MENU_COLUMN_GAP =
        6, /* clear pixels between a row's flex column (the name, the value) and the fixed column before or after it: one character of the list font (5 columns with its spacing) and one more, so a cut name does not read as part of the tag (Em, 2026-12-17) */
    MENU_LABEL_W = 46, /* the label column of a gauge row */
    MENU_VALUE_W = 34, /* the value column of a gauge row */
    MENU_GAUGE_H = 5,  /* the bar of a gauge row */
    MENU_GAUGE_GAP = 3 /* clear columns between the bar and the value */
};

/** One screen of rows under a title bar. A panel flag means the list has that panel (it draws the closed edge tab and the list is inset as the stock does). */
typedef struct menu_list {
    const char *title;        /**< the title bar's text */
    const char *const *names; /**< the row texts */
    const uint8_t *checked;   /**< one flag per row for check rows, or NULL for plain rows */
    uint32_t count;           /**< the rows in all */
    uint32_t first;           /**< the first visible row */
    uint32_t selected;        /**< the highlighted row, or MENU_NO_SELECTION */
    int32_t left_panel;       /**< nonzero: the list has a left panel */
    int32_t right_panel;      /**< nonzero: the list has a right panel */
} menu_list;

/** The title strip and the list box of a screen: the stock popup menu has no hint strip. */
static inline void menu_screen_split(const dk_canvas *screen, dk_sub_canvas *title,
                                     dk_sub_canvas *body)
{
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2];
    dk_layout_rows_sized(screen, 2, 0, sizes, part);
    *title = part[0];
    *body = part[1];
}

/** Draws a list screen: the title bar, the rows (check rows with `checked`), the scroll bar when the list is longer than its box, then the closed edge tabs of its panels. */
static inline void menu_list_draw(const dk_canvas *screen, const menu_list *list)
{
    enum { ROWS_MAX = 8 };
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    const dk_check_list_style marks = dk_check_list_style_of(&compact);
    const dk_scrollbar_style scroll = dk_scrollbar_style_stock();
    dk_sub_canvas title, body, inner, area, bar, row[ROWS_MAX];
    uint32_t shown;
    menu_screen_split(screen, &title, &body);
    dk_title_bar_draw(&title.canvas, list->title, 0);
    inner = dk_layout_inset(&body.canvas, list->left_panel ? DK_PANEL_MAIN_X_WITH_LEFT : 0, 0,
                            list->right_panel ? DK_PANEL_MAIN_X_WITH_LEFT : 0, 0);
    dk_layout_list_area(&inner.canvas, &area, &bar);
    shown = dk_layout_list_visible(&area.canvas, compact.pitch);
    shown = shown < list->count - list->first ? shown : list->count - list->first;
    dk_layout_list_rows(&area.canvas, compact.pitch, shown, row);
    for (uint32_t i = 0; i < shown; i++) {
        uint32_t at = list->first + i;
        int selected = at == list->selected;
        if (list->checked)
            dk_check_list_draw(&row[i].canvas, list->checked[at], list->names[at], selected,
                               &marks);
        else
            dk_selection_row_draw(&row[i].canvas, 0, list->names[at], selected, &compact);
    }
    dk_scrollbar_draw(&bar.canvas, list->first, shown, list->count, &scroll);
    if (list->left_panel) {
        const dk_side_panel_view tab = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
        dk_side_panel_draw(screen, &tab, 0);
    }
    if (list->right_panel) {
        const dk_side_panel_view tab = {DK_PANEL_SIDE_RIGHT, 0, 0, 0, 0, 0, 0};
        dk_side_panel_draw(screen, &tab, 0);
    }
}

/** The DIGIKIT root, the stock settings list: its left pane (the settings pane component) and four rows in the settings bar. A non-NULL `icon` is placed by digikit's own choice (Em 2026-12-17), not the
    stock slot at the pane's foot: centred across the pane, in the box under the title's rule. */
static inline void menu_root_draw(const dk_canvas *screen, const dk_glyph *icon)
{
    static const char *const rows[4] = {"ABOUT", "HEALTH", "MEMORY", "MODULES"};
    const dk_selection_row_style settings = dk_selection_row_style_stock();
    dk_settings_pane_style style = dk_settings_pane_style_stock();
    dk_sub_canvas pane = dk_canvas_sub(screen, 0, 0, DK_SETTINGS_PANE_W, (int32_t)screen->height),
                  bar = dk_layout_inset(
                      screen, DK_SETTINGS_PANE_W, 0,
                      (int32_t)screen->width - DK_SETTINGS_PANE_W - DK_LIST_SETTINGS_BAR_W, 0),
                  row[4];
    if (icon) {
        const int32_t room = (int32_t)screen->height - DK_SETTINGS_PANE_RULE_Y - 1 - icon->h;
        style.icon = icon;
        style.icon_x = (DK_SETTINGS_PANE_W - icon->w) / 2;
        style.icon_bottom =
            (int32_t)screen->height - (DK_SETTINGS_PANE_RULE_Y + 1 + room / 2) - icon->h;
    }
    dk_layout_list_rows(&bar.canvas, settings.pitch, 4, row);
    for (unsigned i = 0; i < 4; i++)
        dk_selection_row_draw(&row[i].canvas, 0, rows[i], i == 3, &settings);
    dk_settings_pane_draw(&pane.canvas, "DIGIKIT", &style);
}

/** The title bar and the row boxes of a page of `count` rows of the compact pitch: draws the title, fills `row` (at most 8) and returns how many rows fit. The rows are boxes inside
    `body`, which the caller keeps alive while it draws them. */
static inline uint32_t menu_page_rows(const dk_canvas *screen, const char *title, uint32_t count,
                                      dk_sub_canvas *body, dk_sub_canvas row[8])
{
    dk_sub_canvas head;
    uint32_t shown;
    menu_screen_split(screen, &head, body);
    dk_title_bar_draw(&head.canvas, title, 0);
    shown = dk_layout_list_visible(&body->canvas, DK_LIST_COMPACT_PITCH);
    shown = shown < count ? shown : count;
    dk_layout_list_rows(&body->canvas, DK_LIST_COMPACT_PITCH, shown, row);
    return shown;
}

/** Label and value rows in `area`: the labels in a column as wide as the widest, `values[i]` in the rest, cut when it does not fit. */
static inline void menu_info_rows_draw(const dk_canvas *area, const char *const *labels,
                                       const char *const *values, uint32_t count)
{
    dk_sub_canvas row[8];
    uint32_t shown = dk_layout_list_visible(area, DK_LIST_COMPACT_PITCH);
    const dk_column_spec spec[2] = {
        {DK_COLUMN_FIXED, dk_layout_widest_text(area, labels, count), MENU_COLUMN_GAP},
        {DK_COLUMN_FLEX, 0, 0}};
    shown = shown < count ? shown : count;
    dk_layout_list_rows(area, DK_LIST_COMPACT_PITCH, shown, row);
    for (uint32_t i = 0; i < shown; i++) {
        const dk_column_cell cell[2] = {{labels[i], DK_ALIGN_LEFT}, {values[i], DK_ALIGN_LEFT}};
        const dk_column_row_view view = {0, 2, spec, cell};
        dk_column_row_draw(&row[i].canvas, &view, 0, 0, 0);
    }
}

/** A page of label and value rows under a title bar (an info page). */
static inline void menu_info_draw(const dk_canvas *screen, const char *title,
                                  const char *const *labels, const char *const *values,
                                  uint32_t count)
{
    dk_sub_canvas head, body;
    menu_screen_split(screen, &head, &body);
    dk_title_bar_draw(&head.canvas, title, 0);
    menu_info_rows_draw(&body.canvas, labels, values, count);
}

/** One gauge row: the label, a bar of `level` in `max` when `max` is nonzero, and the value text. */
static inline void menu_gauge_row_draw(const dk_canvas *row, const char *label, const char *value,
                                       uint32_t level, uint32_t max)
{
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    const int32_t sizes[3] = {MENU_LABEL_W, 0, MENU_VALUE_W};
    dk_sub_canvas col[3];
    dk_layout_cols_sized(row, 3, 0, sizes, col);
    dk_selection_row_draw(&col[0].canvas, 0, label, 0, &compact);
    if (max) {
        dk_sub_canvas room = dk_layout_inset(&col[1].canvas, 0, 0, MENU_GAUGE_GAP, 0);
        dk_sub_canvas bar = dk_layout_place(&room.canvas, (int32_t)room.canvas.width, MENU_GAUGE_H,
                                            DK_ALIGN_LEFT, DK_ALIGN_MIDDLE);
        dk_value_bar_draw(&bar.canvas, level, max, 0);
    }
    dk_selection_row_draw(&col[2].canvas, 0, value, 0, &compact);
}

/** A page of gauge rows under a title bar (HEALTH, MEMORY). */
static inline void menu_gauge_page_draw(const dk_canvas *screen, const char *title,
                                        const char *const *labels, const char *const *values,
                                        const uint32_t *levels, const uint32_t *maxes,
                                        uint32_t count)
{
    dk_sub_canvas body, row[8];
    uint32_t shown = menu_page_rows(screen, title, count, &body, row);
    for (uint32_t i = 0; i < shown; i++)
        menu_gauge_row_draw(&row[i].canvas, labels[i], values[i], levels[i], maxes[i]);
}
#endif
