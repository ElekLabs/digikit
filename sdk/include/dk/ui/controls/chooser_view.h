/* <dk/ui/controls/chooser_view.h>: the sample chooser's view, a composite component of the system package (runtime/apps/ui-components/focus/chooser_view.c) that a module reaches through the imports
   declared below (`kind = "helper"` in sdk/decl/imports/runtime.toml: a module that calls one carries the runtime version that serves it). It composes the focus (<dk/ui/controls/focus.h>) and the
   drawing components: two levels, each with its own list focus, a right side panel and an INFO text page, the routing of every key and the drawing of the screen. The module owns the state
   (`dk_chooser_view`, a struct it keeps) and gives the component its rows and its events; the component keeps no state of its own (immediate mode).

   The module's glue is the view's three callbacks (`draw` and `input` call `dk_chooser_view_draw` and `dk_chooser_view_input`) and the flow that decides what a key means (sdk/src/chooser/chooser.c).

   The component pulls: each frame it asks `count` and then `cell` for each row of its window only. The flow owns every row index (the ".." row, the status rows and "+N MORE" are rows of the flow).
   Two levels, each with its own cursor (a return to the slot list restores the slot you came from):
     slot list       the rows as a list with a tall cursor block (`dk_focus_list_draw`), the title bar over them;
     file browser    the stock sample browser's look and keys (finding 234): a folder bar, plain rows at pitch 8, the window follows the cursor, FUNC pages by 7, the level knob does nothing,
                     FUNC with LEFT or RIGHT walks the folders (`walk`), NO goes back.
   RIGHT on a row asks the flow for a side panel (`panel_open`); YES on a panel row reports it (`action`) and closes the panel. The INFO page pulls its lines like the rows.
   Hand-written; no allocation. Flashed code never includes it. */
#ifndef DK_UI_CONTROLS_CHOOSER_VIEW_H
#define DK_UI_CONTROLS_CHOOSER_VIEW_H
#include <stddef.h>
#include <stdint.h>
#include <dk/chooser/cell.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>
#include <dk/ui/controls/focus.h>

/** The levels of the view. */
enum { DK_CHOOSER_LEVEL_SLOTS = 0, DK_CHOOSER_LEVEL_BROWSER = 1, DK_CHOOSER_LEVELS = 2 };

/** Limits of the view. */
enum {
    DK_CHOOSER_PANEL_ROWS = 4,  /**< the rows of the side panel, the most */
    DK_CHOOSER_PANEL_TEXT = 16, /**< a panel row, NUL included */
    DK_CHOOSER_TITLE_TEXT = 32, /**< the title, NUL included */
    DK_CHOOSER_FOLDER_TEXT = 40 /**< the folder bar, NUL included */
};

/** The room of one focus in the state. The Rust state of a focus is larger on a 64-bit host than on the device (focus.h): a host build, the stories, gives it more room. */
#if __STDC_HOSTED__
enum { DK_CHOOSER_FOCUS_ROOM = 1024 };
#else
enum { DK_CHOOSER_FOCUS_ROOM = sizeof(dk_focus) };
#endif

/** The rows of one level: the flow fills it and keeps it (static); the view only calls it. Every call is made in the UI task. */
typedef struct dk_chooser_rows {
    uint32_t size;                /**< `sizeof (dk_chooser_rows)` */
    uint32_t (*count)(void *arg); /**< the rows now; 0 while they are not known */
    void (*cell)(
        void *arg, uint32_t row,
        dk_chooser_cell *
            out); /**< writes row `row` into `out`, whose three texts are empty; the flow may use one scratch for its paths */
    const char *empty; /**< NULL, or the text shown centred when `count` is 0 */
    void *arg;         /**< passed to both calls */
} dk_chooser_rows;

/** The size of the first version of `dk_chooser_rows`: the least `size` the rows may have. Never changes. A field added later reads as absent for an older module. */
#define DK_CHOOSER_ROWS_SIZE_V1                                                                    \
    (offsetof(dk_chooser_rows, arg) + sizeof(((dk_chooser_rows *)0)->arg))

/** What the keys mean: the flow's decisions. Every call is optional (NULL is "nothing"). The view's state is settled before each call. */
typedef struct dk_chooser_events {
    uint32_t size;                           /**< `sizeof (dk_chooser_events)` */
    void (*picked)(void *arg, uint32_t row); /**< YES on `row` */
    void (*back)(void *arg);                 /**< NO on the list */
    void (*panel_open)(
        void *arg,
        uint32_t
            row); /**< RIGHT on `row`: the flow calls `dk_chooser_view_set_panel` (nothing opens when it does not) */
    void (*action)(
        void *arg, uint32_t row,
        uint32_t
            item); /**< YES on item `item` of the panel opened for `row`; the panel is closed already */
    void (*walk)(void *arg,
                 int32_t direction); /**< FUNC with LEFT (-1) or RIGHT (1) in the browser */
    void *arg;                       /**< passed to every call */
} dk_chooser_events;

/** The size of the first version of `dk_chooser_events`, as `DK_CHOOSER_ROWS_SIZE_V1`. Never changes. */
#define DK_CHOOSER_EVENTS_SIZE_V1                                                                  \
    (offsetof(dk_chooser_events, arg) + sizeof(((dk_chooser_events *)0)->arg))

/** The lines of the INFO page, pulled on every draw: no copy, no size limit. The flow fills it and keeps it (static); the text of `line` stays valid until the next call of `line`.
 *  Every draw calls `count` before it calls `line` (the page measures its rows first, then draws them, and each of the two starts with `count`), so `count` may rebuild what `line` reads. A key (a scroll) calls neither: it moves by the size the last draw found. */
typedef struct dk_chooser_lines {
    uint32_t size;                /**< `sizeof (dk_chooser_lines)` */
    uint32_t (*count)(void *arg); /**< the lines now */
    const char *(*line)(
        void *arg,
        uint32_t i); /**< line `i`, below `count`, without a newline; the page wraps it by width */
    void *arg;       /**< passed to both calls */
} dk_chooser_lines;

/** The size of the first version of `dk_chooser_lines`, as `DK_CHOOSER_ROWS_SIZE_V1`. Never changes. */
#define DK_CHOOSER_LINES_SIZE_V1                                                                   \
    (offsetof(dk_chooser_lines, arg) + sizeof(((dk_chooser_lines *)0)->arg))

/** One level of the state (private). */
typedef struct dk_chooser_level {
    union {
        dk_focus focus;                      /**< private: the level's focus */
        uint8_t room[DK_CHOOSER_FOCUS_ROOM]; /**< private: the room of the focus on every build */
    };
    dk_component list;               /**< private: the list component */
    dk_component panel;              /**< private: the right side panel component */
    dk_component info;               /**< private: the INFO text page component */
    const dk_chooser_rows *rows;     /**< private: the level's rows */
    const dk_chooser_events *events; /**< private: the level's events */
    uint32_t pending;                /**< private: the row `dk_chooser_view_select` asked for */
    int32_t has_pending;             /**< private: 1 while `pending` waits for the next draw */
} dk_chooser_level;

/** The state of the view. Caller-owned and opaque: make it with `dk_chooser_view_attach`, then use only the verbs. Private fields.
 *  The module owns this struct and the package writes it, so it can grow only with a MINOR of the runtime: a module of an older PATCH loads on a newer runtime of the same MINOR. The size check of
 *  `dk_chooser_view_attach_sized` is the net under that rule, not the mechanism. The structs that the package only reads (the rows, the events and the lines) can grow with a PATCH. */
typedef struct dk_chooser_view {
    uint32_t
        size; /**< written by `dk_chooser_view_attach`: `sizeof (dk_chooser_view)` of the header the module was built with */
    dk_ui_view *view;                       /**< private: the module's view */
    int32_t shown;                          /**< private: the level on screen */
    char title[DK_CHOOSER_TITLE_TEXT];      /**< private: the title of the slot list */
    char folder[DK_CHOOSER_FOLDER_TEXT];    /**< private: the folder bar of the browser */
    dk_chooser_level lv[DK_CHOOSER_LEVELS]; /**< private: the levels */
    dk_chooser_cell cell; /**< private: the cell the row function builds an item from */
    char panel_text[DK_CHOOSER_PANEL_ROWS][DK_CHOOSER_PANEL_TEXT]; /**< private: the panel rows */
    const char
        *panel_ptr[DK_CHOOSER_PANEL_ROWS]; /**< private: the panel rows as the draw reads them */
    uint32_t panel_n;                      /**< private: the rows of the panel */
    const dk_chooser_lines *info;          /**< private: the lines of the INFO page now shown */
} dk_chooser_view;

/** The import behind `dk_chooser_view_attach`: `size` is the bytes of the caller's `dk_chooser_view` (what its header was built with). Makes `v` the state of the module's open view `view`: clears the first `size`
 *  bytes, makes a focus for each level (a list, a right panel and a text page) and keeps `title` (the slot list's title bar, copied). The level SLOTS is shown. A NULL `v`, a `size` below what the runtime's
 *  state needs or a focus that cannot be made is refused and logged: nothing is left half made, `v->size` stays 0, and every other verb then does nothing. The log names both sizes.
 *  @return 0, or a negative DK_E_* code */
int32_t dk_chooser_view_attach_sized(dk_chooser_view *v, dk_ui_view *view, const char *title,
                                     uint32_t size);

/** Makes `v` the state of the module's open view `view` (see `dk_chooser_view_attach_sized`, which gets the size of this header's struct).
 *  @return 0, or a negative DK_E_* code */
static inline int32_t dk_chooser_view_attach(dk_chooser_view *v, dk_ui_view *view,
                                             const char *title)
{
    return dk_chooser_view_attach_sized(v, view, title, (uint32_t)sizeof(dk_chooser_view));
}
/** Gives `level` its rows and events (kept by pointer: static memory). The cursor of the level is kept. A `rows` or `events` whose `size` is below the first version is refused and logged. */
void dk_chooser_view_set_level(dk_chooser_view *v, int32_t level, const dk_chooser_rows *rows,
                               const dk_chooser_events *events);
/** Shows `level`: its focus, its cursor, no side panel. Its chords go to the view pool. */
void dk_chooser_view_show(dk_chooser_view *v, int32_t level);
/** The folder bar of the browser level (copied; cut to what fits). */
void dk_chooser_view_set_folder(dk_chooser_view *v, const char *text);
/** Puts the cursor of `level` on `row`. Applied at the next draw, when `count` is the count of that moment, and kept in range: a row that does not exist (yet) gives the last. */
void dk_chooser_view_select(dk_chooser_view *v, int32_t level, uint32_t row);
/** The row of the cursor of `level` (0 when there is none). */
uint32_t dk_chooser_view_selected(dk_chooser_view *v, int32_t level);
/** The rows of the side panel for the row of the cursor: `n` texts (at most `DK_CHOOSER_PANEL_ROWS`, each cut to `DK_CHOOSER_PANEL_TEXT` - 1), copied. Call it from the `panel_open` event: the panel
 *  opens with the cursor on the first row. `n` 0 opens nothing. */
void dk_chooser_view_set_panel(dk_chooser_view *v, const char *const *texts, uint32_t n);
/** Opens the INFO page over `lines` (kept by pointer: static memory; pulled at every draw, so the page shows the flow's state as it is then). The page component wraps the lines by width; NO closes the page.
 *  A `lines` below the first version of the struct is refused and logged. */
void dk_chooser_view_set_info(dk_chooser_view *v, const dk_chooser_lines *lines);
/** The view's `draw` callback: draws the shown level, the panel or the INFO page into `canvas`. */
void dk_chooser_view_draw(dk_chooser_view *v, const dk_canvas *canvas);
/** The view's `input` callback: routes `event` through the focus of the shown level and calls the flow's events.
 *  @return 1 when the key was used, 0 to leave it to the view pool's defaults */
int32_t dk_chooser_view_input(dk_chooser_view *v, const dk_input_event *event);
#endif
