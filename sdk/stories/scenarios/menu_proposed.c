/* Scenarios: the DIGIKIT menu redesign as drafts (menu redesign draft, step 3), for the design session with Em. Screen stories on the whole screen, composed only from the design-system
   components; the data is fixture data. MODULES is the stock preset browser's layout (finding 210, <dk/ui/components/browser_list.h>) with a check mark, the name and a kind tag in each compact
   row, and the selected module in the tall block: its status in words at the top left (the row's check), its kind in words at the top right (the row's tag), its name in the large font (scrolling when long). Beside it a LEFT panel
   with SORT, FILTER and SEARCH, a RIGHT panel with the actions, and digikit's filter bar (the stock has no filter indicator). Em's answers (2026-12-17): only modules are rows (a service is a
   dependency, and a module with unmet service needs is hidden), the size is on the INFO page only, the filter is a multi-select list, the filter bar stays at the bottom. Each caption names the
   audit question the story answers (digikit-menu-audit.md section 8). */
#include <dk/shared/module_words.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../runtime/apps/digikit-menu/src/dkm_pages.h"
#include "../../../runtime/apps/digikit-menu/src/rows_screen.c" /* INFO, ABOUT, HEALTH and MEMORY: the views and these stories draw them with this one function */
#include "../../../runtime/apps/digikit-menu/src/root_screen.c"
#include "../../../runtime/apps/digikit-menu/src/browser_screen.c" /* the screen of the MODULES browser: the view and these stories draw it with this one function */

enum { PROPOSED_ALL = 9, PROPOSED_LONG = 3 };

/* the kinds of module the fixture card has, as the categories of the one dictionary (sdk/decl `module_category`): the tag each shows at the right of its row and the words each shows at the top
   right of the tall block come from <dk/shared/module_words.h> */
typedef enum { KIND_MACHINE, KIND_FX, KIND_TOOL, KIND_LFO_SHAPE, KIND_COUNT } proposed_kind;
static const uint8_t proposed_kind_category[KIND_COUNT] = {
    DK_MODULE_CATEGORY_MACHINES, DK_MODULE_CATEGORY_FX, DK_MODULE_CATEGORY_TOOLS,
    DK_MODULE_CATEGORY_LFO};
static const char *proposed_kind_word(proposed_kind k)
{
    return dk_module_category_word(proposed_kind_category[k]);
}
static const char *proposed_kind_tag(proposed_kind k)
{
    return dk_module_category_tag(proposed_kind_category[k]);
}

/* the status of a module in the tall block's top left: a loaded one, a change that is pending, or a module that cannot load; none for a module that is simply not loaded */
typedef enum {
    STATUS_NONE,
    STATUS_LOADED,
    STATUS_LOAD,
    STATUS_UNLOAD,
    STATUS_NEEDS_UPDATE,
    STATUS_TOO_BIG,
    STATUS_COUNT
} proposed_status;
static const char *const proposed_status_words[STATUS_COUNT] = {
    0, "LOADED", "WILL LOAD", "WILL UNLOAD", "NEEDS UPDATE", "TOO BIG"};

/* one module of the fixture card (a name is the module's own, the author is on its info page); `checked` is the check of the row, the status says what the check means for the card */
typedef struct proposed_module {
    const char *name;
    proposed_kind kind;
    uint8_t checked;
    proposed_status status;
} proposed_module;

/* every module of the fixture card, in name order within a kind */
static const proposed_module proposed_all[PROPOSED_ALL] = {
    {"FM 4OP", KIND_MACHINE, 0, STATUS_NONE},
    {"SUPERSAW", KIND_MACHINE, 1, STATUS_LOADED},
    {"WAVETABLE", KIND_MACHINE, 1, STATUS_LOADED},
    {"CHORUS", KIND_FX, 0, STATUS_NONE},
    {"DELAY", KIND_FX, 1, STATUS_LOADED},
    {"REVERB", KIND_FX, 1, STATUS_NEEDS_UPDATE},
    {"LFO SHAPES", KIND_LFO_SHAPE, 0, STATUS_UNLOAD},
    {"SEQ LOG", KIND_TOOL, 1, STATUS_LOAD},
    {"TAG MANAGER", KIND_TOOL, 0, STATUS_TOO_BIG}};
/* a name wider than its room: the compact row cuts it, and the tall block scrolls it */
static const proposed_module proposed_long[PROPOSED_LONG] = {
    {"FM 4OP", KIND_MACHINE, 0, STATUS_NONE},
    {"THE LONG WAVETABLE SYNTH MACHINE", KIND_MACHINE, 1, STATUS_LOADED},
    {"REVERB", KIND_FX, 1, STATUS_LOADED}};

/* the modules of `all` of one kind, in order: what a filter on that kind leaves; returns how many */
static uint32_t proposed_of_kind(proposed_kind kind, proposed_module *out)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < PROPOSED_ALL; i++)
        if (proposed_all[i].kind == kind)
            out[n++] = proposed_all[i];
    return n;
}

/* the items of a filter panel: `first` (the row that clears), then one row per kind, the kind words of the one table */
static void proposed_kind_items(const char *first, const char *items[KIND_COUNT + 1])
{
    items[0] = first;
    for (uint32_t k = 0; k < KIND_COUNT; k++)
        items[k + 1] = proposed_kind_word(k);
}

/* the browser items of `count` modules: the status and the kind in words for the tall block, the check and the kind tag for the compact row */
static void proposed_items(const proposed_module *m, uint32_t count, dk_browser_item *item)
{
    for (uint32_t i = 0; i < count; i++) {
        item[i] = dk_browser_item_make(
            proposed_status_words[m[i].status], m[i].name, proposed_kind_word(m[i].kind),
            m[i].checked ? dk_check_list_mark() : 0, proposed_kind_tag(m[i].kind));
    }
}

/* One scene of the MODULES browser: the fixture state the screen draws. `steps` is how far the cursor name has scrolled; `bar` the text at the foot (NULL for none); `left` and `right` the panels (a NULL
   left is the closed left panel, the view's default; a NULL right is the closed right panel, as the view has it). */
typedef struct proposed_scene {
    const proposed_module *m;
    uint32_t count, cursor;
    int32_t steps;
    const char *bar;
    const dk_search_bar_style *bar_style;
    const dk_side_panel_view *left, *right;
} proposed_scene;

static void proposed_draw(const dk_canvas *c, const proposed_scene *scene)
{
    const dk_side_panel_view closed = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
    const dk_side_panel_view closed_right = {DK_PANEL_SIDE_RIGHT, 0, 0, 0, 0, 0, 0};
    dk_browser_item item[PROPOSED_ALL];
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text bar_scroll = dk_scroll_text_make();
    dk_browser_view list = dk_browser_view_make(item, scene->count);
    browser_screen screen = {list,
                             &scroll,
                             scene->bar,
                             scene->bar_style,
                             &bar_scroll,
                             scene->left ? scene->left : &closed,
                             scene->right ? scene->right : &closed_right};
    screen.list.cursor = scene->cursor;
    screen.list.empty = "NO MODULES OF THIS TYPE";
    proposed_items(scene->m, scene->count, item);
    dk_scroll_text_wind(&scroll, scene->steps * DK_SCROLL_TEXT_STEP_MS);
    browser_screen_draw(c, &screen);
}

/* the list of `count` modules with the cursor on `cursor`, the left panel closed, no bar */
static void proposed_list(const dk_canvas *c, const proposed_module *m, uint32_t count,
                          uint32_t cursor, int32_t steps)
{
    const proposed_scene scene = {m, count, cursor, steps, 0, 0, 0, 0};
    proposed_draw(c, &scene);
}

/* MODULES in the browser's layout: the tall block on the cursor module, check, name and kind tag in the rows around it, the left panel closed */
static void menu_proposed_modules(const dk_canvas *c)
{
    proposed_list(c, proposed_all, PROPOSED_ALL, 1, 0);
}
/* the LEFT panel, in the stock manager's order where it fits (finding 204: SORT, FILTER; SEARCH comes later); FILTER highlighted. The stock VIEW and SEL BANK have no meaning here */
static void menu_proposed_left_panel(const dk_canvas *c)
{
    static const char *const items[] = {"SORT NAME", "FILTER"};
    const dk_side_panel_view panel = {DK_PANEL_SIDE_LEFT, 1, items, 2, 0, 0, 1};
    const proposed_scene scene = {proposed_all, PROPOSED_ALL, 1, 0, 0, 0, &panel, 0};
    proposed_draw(c, &scene);
}
/* SORT: its keys as check rows, the one in force ticked; the cursor starts on it */
static void menu_proposed_sort_panel(const dk_canvas *c)
{
    static const char *const items[] = {"NAME", "KIND", "LOADED"};
    static const uint8_t checked[] = {0, 1, 0};
    const dk_side_panel_view panel = {DK_PANEL_SIDE_LEFT, 1, items, 3, checked, 0, 1};
    const proposed_scene scene = {proposed_all, PROPOSED_ALL, 1, 0, 0, 0, &panel, 0};
    proposed_draw(c, &scene);
}
/* FILTER: a check list in the panel as the stock tag filter is (`<CLEAR>` and values, any number checked); here FX and TOOL */
static void menu_proposed_filter_multi(const dk_canvas *c)
{
    const char *items[KIND_COUNT + 1];
    static const uint8_t checked[] = {0, 0, 1, 1, 0};
    proposed_kind_items("<CLEAR>", items);
    const dk_side_panel_view panel = {DK_PANEL_SIDE_LEFT, 1, items, 5, checked, 0, 2};
    const proposed_scene scene = {proposed_all, PROPOSED_ALL, 1, 0, 0, 0, &panel, 0};
    proposed_draw(c, &scene);
}
/* a filter is active: only its rows, and digikit's filter bar at the foot; the list ends above the bar, so its lowest row is cut there as the browser cuts a row at its box's edge */
static void menu_proposed_filtered(const dk_canvas *c)
{
    proposed_module fx[PROPOSED_ALL];
    const uint32_t n = proposed_of_kind(KIND_FX, fx);
    const proposed_scene scene = {fx, n, 1, 0, proposed_kind_word(KIND_FX), 0, 0, 0};
    proposed_draw(c, &scene);
}
/* a filter hides rows that have pending checks: the bar counts them (question 6); NO would still ask APPLY 3 CHANGES? */
static void menu_proposed_filtered_pending(const dk_canvas *c)
{
    proposed_module fx[PROPOSED_ALL];
    const uint32_t n = proposed_of_kind(KIND_FX, fx);
    const proposed_scene scene = {fx, n, 1, 0, "FX +2 HIDDEN", 0, 0, 0};
    proposed_draw(c, &scene);
}
/* a filter with no rows: the browser's empty text (NO MODULES ON CARD is wrong here) and the bar that explains it */
static void menu_proposed_filtered_empty(const dk_canvas *c)
{
    const proposed_scene scene = {0, 0, 0, 0, proposed_kind_word(KIND_LFO_SHAPE), 0, 0, 0};
    proposed_draw(c, &scene);
}
/* a module name wider than its row: the compact row cuts it where the kind tag begins (the tag stays whole) */
static void menu_proposed_long_name(const dk_canvas *c)
{
    proposed_list(c, proposed_long, PROPOSED_LONG, 0, 0);
}
/* the same name in the tall block, at the start of its scroll: the stock waits 0.9 s here (finding 209) */
static void menu_proposed_long_name_start(const dk_canvas *c)
{
    proposed_list(c, proposed_long, PROPOSED_LONG, 1, 0);
}
/* part-way: one character a step, the kind and status above do not move */
static void menu_proposed_long_name_mid(const dk_canvas *c)
{
    proposed_list(c, proposed_long, PROPOSED_LONG, 1, 13);
}
/* at the end of the scroll, where the last of the name shows and it waits before turning back */
static void menu_proposed_long_name_end(const dk_canvas *c)
{
    proposed_list(c, proposed_long, PROPOSED_LONG, 1, 20);
}
/* SEARCH (later): the stock search bar at the foot of the list; FN+NO clears it */
static void menu_proposed_search(const dk_canvas *c)
{
    static const proposed_module found[3] = {{"SUPERSAW", KIND_MACHINE, 1, STATUS_LOADED},
                                             {"REVERB", KIND_FX, 1, STATUS_LOADED},
                                             {"TAG MANAGER", KIND_TOOL, 0, STATUS_NONE}};
    const dk_search_bar_style stock = dk_search_bar_style_stock();
    const proposed_scene scene = {found, 3, 0, 0, "ER", &stock, 0, 0};
    proposed_draw(c, &scene);
}
/* the RIGHT panel: the actions of the highlighted module, UNLOAD for a loaded one (LOAD otherwise) and INFO; SETTINGS... comes when a stock page can open over the view */
static void menu_proposed_actions(const dk_canvas *c)
{
    static const char *const items[] = {"UNLOAD", "INFO"};
    const dk_side_panel_view panel = {DK_PANEL_SIDE_RIGHT, 1, items, 2, 0, 0, 1};
    const proposed_scene scene = {proposed_all, PROPOSED_ALL, 5, 0, 0, 0, 0, &panel};
    proposed_draw(c, &scene);
}
/* INFO of a module as a page of label and value rows: the rows the model decides (runtime/core/menu-list info.rs), drawn by the view's own function; more rows than fit show the scroll bar */
static void proposed_copy(char *to, const char *from)
{
    while ((*to++ = *from++)) {
    }
}
static const char *const info_labels[] = {"KIND", "VERSION", "AUTHOR", "SIZE",  "DSP",
                                          "CPU",  "NEEDS",   "FITS",   "STATUS"};
static const char *const info_values[] = {
    "FX", "1.2.0", "DK", "212K", "12%", "1%", "DK-OSC", "NO: DSP 400K > 254K FREE", "LOADED"};
static uint32_t proposed_info_row(void *arg, uint32_t i, dkm_row *out)
{
    (void)arg;
    if (i < 9) {
        proposed_copy(out->label, info_labels[i]);
        proposed_copy(out->value, info_values[i]);
        out->max = 0;
    }
    return 9;
}
static void info_page(const dk_canvas *c, uint32_t first)
{
    const rows_screen page = {"REVERB", 0, 0, proposed_info_row, 0, first};
    rows_screen_draw(c, &page);
}
static void menu_proposed_info(const dk_canvas *c)
{
    info_page(c, 0);
}
/* the same page scrolled to its last rows */
static void menu_proposed_info_scrolled(const dk_canvas *c)
{
    info_page(c, 3);
}
/* The pages below are the device's own screens (runtime/apps/digikit-menu/src/{root,about,gauge}_screen.c) over the rows the device's Rust decides (the `dkm_*` symbols); only the facts are
   the story's. */

/* HEALTH as value rows: a bar where the figure is a share, a number where it is a size */
static uint32_t proposed_health_row(void *arg, uint32_t i, dkm_row *out)
{
    static const DkrtHealth facts = {.flags = DKRT_HEALTH_MODULE | DKRT_HEALTH_CPU |
                                              DKRT_HEALTH_DSP | DKRT_HEALTH_STORE,
                                     .cpu_x10 = 120,
                                     .dsp_avg_x10 = 410,
                                     .dsp_max_x10 = 630,
                                     .arena_free = 412 * 1024,
                                     .arena_largest = 300 * 1024,
                                     .dsp_area_total = 256 * 1024,
                                     .dsp_area_free = 96 * 1024,
                                     .dsp_area_largest = 96 * 1024,
                                     .card_sectors = 58000000,
                                     .store_used = 3481,
                                     .store_free = 29000000};
    (void)arg;
    return dkm_health_row(&facts, i, out);
}
static void menu_proposed_health(const dk_canvas *c)
{
    const rows_screen page = {"HEALTH", 0, 1, proposed_health_row, 0, 0};
    rows_screen_draw(c, &page);
}

/* MEMORY as value rows: one per pool */
static uint32_t proposed_pool_row(void *arg, uint32_t i, dkm_row *out)
{
    static const DkrtPool pools[] = {
        {DKRT_OWNER_CORE, DKRT_POOL_ARENA, 524288, 193986, 0, 0, {'C', 'P', 'U', ' '}},
        {DKRT_OWNER_CORE, DKRT_POOL_DSP_AREA, 262144, 214958, 0, 0, {'D', 'S', 'P', ' '}},
        {DKRT_OWNER_CORE, DKRT_POOL_HEAP, 4194304, 880803, 0, 0, {'R', 'A', 'M', ' '}},
        {DKRT_OWNER_CORE, DKRT_POOL_DSP_COST, 100, 44, 0, 0, {'C', 'Y', 'C', ' '}},
        {1, 1, 8, 3, 0, 0, {'M', 'A', 'C', 'H'}},
        {1, 2, 8, 2, 0, 0, {'F', 'X', ' ', ' '}},
        {1, 3, 128, 12, 0, DKRT_LIMIT_INTERNAL, {'M', 'O', 'D', 'S'}}};
    (void)arg;
    return dkm_memory_row(pools, sizeof pools / sizeof pools[0], 412 * 1024, i, out);
}
static void memory_page(const dk_canvas *c, uint32_t first)
{
    const rows_screen page = {"MEMORY", 0, 1, proposed_pool_row, 0, first};
    rows_screen_draw(c, &page);
}
static void menu_proposed_memory(const dk_canvas *c)
{
    memory_page(c, 0);
}
static void menu_proposed_memory_scrolled(const dk_canvas *c)
{
    memory_page(c, 1);
}

static void root_page(const dk_canvas *c, const char *safe, uint32_t cursor)
{
    char rows[DKM_ROOT_ROWS][DKM_ROOT_TEXT];
    const char *text[DKM_ROOT_ROWS];
    const uint32_t count = dkm_root_rows(safe, rows);
    for (uint32_t i = 0; i < count; i++)
        text[i] = rows[i];
    const root_screen page = {dk_story_glyph("brand/logo-medium"), text, count, cursor};
    root_screen_draw(c, &page);
}
/* the DIGIKIT root with the logo in the pane near the title, not in the stock icon slot at the foot (a digikit choice, Em 2026-12-17) */
static void menu_proposed_root(const dk_canvas *c)
{
    root_page(c, 0, 3);
}
static void menu_proposed_root_safe_last(const dk_canvas *c)
{
    root_page(c, "2 BAD BOOTS", 5);
}
static void menu_proposed_root_safe(const dk_canvas *c)
{
    root_page(c, "2 BAD BOOTS", 0);
}

/* The DIGIKIT root with module rows (Em, 2026-12-26): the four fixed rows, then one row for each loaded module that has a page, by name. SHORTCUTS is no fixed row: it is a module's row. The rows are
   fixture data on the root's own draw function. */
enum { PROPOSED_ROOT_FIXED = 4, PROPOSED_ROOT_MAX = 7 };
typedef struct proposed_root {
    const char *rows[PROPOSED_ROOT_MAX];
    uint32_t count;
} proposed_root;
static const proposed_root proposed_root_none = {{"ABOUT", "HEALTH", "MEMORY", "MODULES"}, 4};
static const proposed_root proposed_root_three = {
    {"ABOUT", "HEALTH", "MEMORY", "MODULES", "PROJECT MANAGER", "SHORTCUTS", "TRACK MANAGER"}, 7};
/* SAMPLE SLICE EDITOR: a made-up name of 19 characters, the most a module's name has */
static const proposed_root proposed_root_long = {
    {"ABOUT", "HEALTH", "MEMORY", "MODULES", "FX ROUTING", "SAMPLE SLICE EDITOR", "SHORTCUTS"}, 7};

static uint32_t root_rows_page(const dk_canvas *c, const proposed_root *r, uint32_t cursor)
{
    const root_screen page = {dk_story_glyph("brand/logo-medium"), r->rows, r->count, cursor};
    return root_screen_draw(c, &page);
}
#define ROOT_ROWS_FRAME(name, rows, cursor)                                                        \
    static void name(const dk_canvas *c)                                                           \
    {                                                                                              \
        root_rows_page(c, &rows, cursor);                                                          \
    }
ROOT_ROWS_FRAME(menu_proposed_root_rows_none, proposed_root_none, 0)
ROOT_ROWS_FRAME(menu_proposed_root_rows_top, proposed_root_three, 0)
ROOT_ROWS_FRAME(menu_proposed_root_rows_last, proposed_root_three, 6)
ROOT_ROWS_FRAME(menu_proposed_root_rows_long_cursor, proposed_root_long, 5)
ROOT_ROWS_FRAME(menu_proposed_root_rows_long_other, proposed_root_long, 6)

/* the root with the hint strip's dotted line in the gap above the first module row: it moves no row, and it scrolls with the list */
static void root_rows_line(const dk_canvas *c, const proposed_root *r, uint32_t cursor)
{
    const dk_selection_row_style row = dk_selection_row_style_stock();
    const uint32_t shown = root_rows_page(c, r, cursor),
                   first = cursor >= shown ? cursor - shown + 1 : 0;
    dk_hint_strip_style line = dk_hint_strip_style_stock();
    const dk_sub_canvas gap =
        dk_canvas_sub(c, DK_SETTINGS_PANE_W, (int32_t)(PROPOSED_ROOT_FIXED - first) * row.pitch - 2,
                      DK_LIST_SETTINGS_BAR_W, 1);
    line.height = 1;
    dk_hint_strip_draw(&gap.canvas, 0, &line);
}
static void menu_proposed_root_rows_line(const dk_canvas *c)
{
    root_rows_line(c, &proposed_root_three, 0);
}
static void menu_proposed_root_rows_line_scrolled(const dk_canvas *c)
{
    root_rows_line(c, &proposed_root_three, 6);
}

/* ABOUT: the digikit logo on the left, in the width of a left panel, and the facts as label and value rows on the right, as the INFO page has them */
static uint32_t proposed_no_unlisted(const void *ctx, uint32_t k, char *name, char *result)
{
    (void)ctx, (void)k, (void)name, (void)result;
    return 0;
}
static uint32_t proposed_about_row(void *arg, uint32_t i, dkm_row *out)
{
    return dkm_about_row(arg, i, out);
}
static void about_page(const dk_canvas *c, const char *safe, const DkrtDiag *diag, uint32_t first)
{
    dkm_about facts = {.version = "0.1.0",
                       .safe = safe,
                       .diag = diag,
                       .unlisted = proposed_no_unlisted,
                       .runtime = 0x001201,
                       .boot_loaded = 3,
                       .boot_count = 3,
                       .modules_loaded = 3,
                       .free = 412 * 1024};
    const rows_screen page = {"ABOUT", dk_story_glyph("brand/logo"), 0, proposed_about_row, &facts,
                              first};
    rows_screen_draw(c, &page);
}
static void menu_proposed_about(const dk_canvas *c)
{
    static const DkrtDiag diag = {0};
    about_page(c, 0, &diag, 0);
}
static const DkrtDiag about_faulted = {
    .dsp_stopped = 1,
    .dsp_crumb = 4 | 2 << 8 | 9 << 16,
    .fault_rows = 3,
    .fault_text = {"FAULT: DSP STOP", "IN DYN-FX-HANG", "FX SEND STEP 2"}};
static void menu_proposed_about_problems(const dk_canvas *c)
{
    about_page(c, "DSP STOPPED", &about_faulted, 0);
}
static void menu_proposed_about_scrolled(const dk_canvas *c)
{
    about_page(c, "DSP STOPPED", &about_faulted, 6);
}

static const dk_story menu_proposed_stories[] = {
    {"menu-proposed-modules", menu_proposed_modules, 0,
     "proposed: MODULES as a preset browser: the tall row shows status, kind and name; the other rows show check, name and kind",
     DK_STORY_SCREEN},
    {"menu-proposed-left-panel", menu_proposed_left_panel, 0,
     "proposed: LEFT opens the panel with SORT and FILTER; FILTER is selected", DK_STORY_SCREEN},
    {"menu-proposed-sort-panel", menu_proposed_sort_panel, 0,
     "proposed: the sort keys NAME, KIND and LOADED, with KIND checked", DK_STORY_SCREEN},
    {"menu-proposed-filter-multi", menu_proposed_filter_multi, 0,
     "proposed: the filter list, with <CLEAR> on top and FX and TOOL checked", DK_STORY_SCREEN},
    {"menu-proposed-filtered", menu_proposed_filtered, 0,
     "proposed: a filter is on: a bar at the bottom names it", DK_STORY_SCREEN},
    {"menu-proposed-filtered-pending", menu_proposed_filtered_pending, 0,
     "proposed: the filter bar counts the checked modules that the filter hides", DK_STORY_SCREEN},
    {"menu-proposed-filtered-empty", menu_proposed_filtered_empty, 0,
     "proposed: no module matches the filter: a message and the filter bar", DK_STORY_SCREEN},
    {"menu-proposed-long-name", menu_proposed_long_name, 0,
     "proposed: a module name that is too long is cut before the kind tag",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"menu-proposed-long-name-start", menu_proposed_long_name_start, 0,
     "proposed: a long name in the tall row, at the start of its scroll", DK_STORY_SCREEN},
    {"menu-proposed-long-name-mid", menu_proposed_long_name_mid, 0,
     "proposed: the long name part of the way through its scroll", DK_STORY_SCREEN},
    {"menu-proposed-long-name-end", menu_proposed_long_name_end, 0,
     "proposed: the long name at the end of its scroll", DK_STORY_SCREEN},
    {"menu-proposed-search", menu_proposed_search, 0,
     "proposed: SEARCH with a search bar at the bottom of the list", DK_STORY_SCREEN},
    {"menu-proposed-actions", menu_proposed_actions, 0,
     "proposed: the RIGHT panel with UNLOAD or LOAD, and INFO", DK_STORY_SCREEN},
    {"menu-proposed-root", menu_proposed_root, 0,
     "the DIGIKIT menu with the logo at the left, near the title", DK_STORY_SCREEN},
    {"menu-proposed-root-safe", menu_proposed_root_safe, 0,
     "the DIGIKIT menu in safe mode: the reason is the first row", DK_STORY_SCREEN},
    {"menu-proposed-root-safe-last", menu_proposed_root_safe_last, 0,
     "the DIGIKIT menu in safe mode, with the cursor on the last of six rows", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-none", menu_proposed_root_rows_none, 0,
     "the DIGIKIT root with no module page: the four fixed rows, no scroll bar", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-top", menu_proposed_root_rows_top, 0,
     "the DIGIKIT root with three module rows, the cursor on ABOUT", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-last", menu_proposed_root_rows_last, 0,
     "the DIGIKIT root with three module rows, scrolled to the last", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-long-cursor", menu_proposed_root_rows_long_cursor, 0,
     "the DIGIKIT root: a module name of 19 characters under the cursor", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-long-other", menu_proposed_root_rows_long_other, 0,
     "the DIGIKIT root: a module name of 19 characters not under the cursor", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-line", menu_proposed_root_rows_line, 0,
     "the DIGIKIT root: a dotted line between the fixed rows and the module rows", DK_STORY_SCREEN},
    {"menu-proposed-root-rows-line-scrolled", menu_proposed_root_rows_line_scrolled, 0,
     "the DIGIKIT root: the dotted line scrolled with the rows", DK_STORY_SCREEN},
    {"menu-proposed-about", menu_proposed_about, 0,
     "ABOUT: the logo at the left and the versions, boot, modules and free space at the right",
     DK_STORY_SCREEN},
    {"menu-proposed-about-problems", menu_proposed_about_problems, 0,
     "ABOUT after a DSP stop: the problem shows first", DK_STORY_SCREEN},
    {"menu-proposed-about-scrolled", menu_proposed_about_scrolled, 0,
     "ABOUT scrolled to the versions below the problems", DK_STORY_SCREEN},
    {"menu-proposed-info", menu_proposed_info, 0,
     "proposed: INFO of a module as rows of labels and values, with a scroll bar", DK_STORY_SCREEN},
    {"menu-proposed-info-scrolled", menu_proposed_info_scrolled, 0,
     "proposed: the INFO page scrolled two rows", DK_STORY_SCREEN},
    {"menu-proposed-health", menu_proposed_health, 0, "HEALTH: values with bars", DK_STORY_SCREEN},
    {"menu-proposed-memory", menu_proposed_memory, 0,
     "MEMORY: one row with a bar for each memory pool", DK_STORY_SCREEN},
    {"menu-proposed-memory-scrolled", menu_proposed_memory_scrolled, 0, "MEMORY scrolled one row",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_menu_proposed(unsigned *count)
{
    *count = (unsigned)(sizeof menu_proposed_stories / sizeof menu_proposed_stories[0]);
    return menu_proposed_stories;
}
