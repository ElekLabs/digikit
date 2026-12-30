/**
 * @file dk/ui/controls/chooser_view.h
 *
 * The chooser view is a full screen with a list of slots, a file browser, a side panel and an INFO page.
 *
 * Use it for a screen of your own that picks a row or a file. You give the state, the rows of the two levels and the functions that run on a key.
 * Call `dk_chooser_view_draw` in the `draw` callback of your screen, and `dk_chooser_view_input` in its `input` callback. The view calls your functions only in the UI task.
 * For the usual slot list and file browser, use <dk/chooser/chooser.h>: it is built on this view.
 *
 * The two levels have their own cursor. The slot level is a list with a tall cursor block below the title bar.
 * The browser level looks and works like the stock sample browser: a folder bar and one-line rows. FUNC moves one page, FUNC with LEFT or RIGHT calls `walk`, and the level knob does nothing.
 *
 * Limits: two levels, 4 rows in the side panel, and no memory is allocated for your rows.
 */
#ifndef DK_UI_CONTROLS_CHOOSER_VIEW_H
#define DK_UI_CONTROLS_CHOOSER_VIEW_H
/* For maintainers: the component is in runtime/apps/ui-components/focus/chooser_view.c, in the system package (`kind = "helper"` in sdk/decl/imports/runtime.toml). It composes the focus
   (<dk/ui/controls/focus.h>) and the drawing components, and keeps no state of its own. The module owns `dk_chooser_view`; the SDK flow is sdk/src/chooser/chooser.c. The browser look follows
   finding 234. It asks `count` and then `cell` for the rows of its window only. Flashed code never includes this header. */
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

/* For maintainers: the Rust state of a focus is larger on a 64-bit host than on the device (focus.h), so a host build (the stories) gives it more room. */
/** The bytes that one level keeps for its cursor state. */
#if __STDC_HOSTED__
enum { DK_CHOOSER_FOCUS_ROOM = 1024 };
#else
enum { DK_CHOOSER_FOCUS_ROOM = sizeof(dk_focus) };
#endif

/** The rows of one level. Keep the struct in static memory. */
typedef struct dk_chooser_rows {
    uint32_t size; /**< `sizeof (dk_chooser_rows)` */
    /** returns the number of rows now; 0 while you do not know them */
    uint32_t (*count)(void *arg);
    /** writes row `row` into `out`; the three texts of `out` are empty when the call starts */
    void (*cell)(void *arg, uint32_t row, dk_chooser_cell *out);
    const char *empty; /**< the text in the centre when there are no rows; NULL for none */
    void *arg;         /**< passed to both calls */
} dk_chooser_rows;

/** The smallest `size` that `dk_chooser_rows` can have. */
#define DK_CHOOSER_ROWS_SIZE_V1                                                                    \
    (offsetof(dk_chooser_rows, arg) + sizeof(((dk_chooser_rows *)0)->arg))

/** The functions that run on a key. Each one can be NULL. Keep the struct in static memory. */
typedef struct dk_chooser_events {
    uint32_t size;                           /**< `sizeof (dk_chooser_events)` */
    void (*picked)(void *arg, uint32_t row); /**< YES or the level push on `row` */
    void (*back)(void *arg);                 /**< NO on the list */
    /** RIGHT on `row`: call `dk_chooser_view_set_panel` here to open the side panel; no call, no panel */
    void (*panel_open)(void *arg, uint32_t row);
    /** YES on row `item` of the panel of list row `row`; the panel is closed before the call */
    void (*action)(void *arg, uint32_t row, uint32_t item);
    void (*walk)(void *arg,
                 int32_t direction); /**< FUNC with LEFT (-1) or RIGHT (1) in the browser */
    void *arg;                       /**< passed to every call */
} dk_chooser_events;

/** The smallest `size` that `dk_chooser_events` can have. */
#define DK_CHOOSER_EVENTS_SIZE_V1                                                                  \
    (offsetof(dk_chooser_events, arg) + sizeof(((dk_chooser_events *)0)->arg))

/**
 * The lines of the INFO page. Keep the struct in static memory.
 * The view calls `count` and then `line` on each draw, two times in one draw, so `count` can prepare the data that `line` reads. A scroll key calls neither.
 */
typedef struct dk_chooser_lines {
    uint32_t size;                /**< `sizeof (dk_chooser_lines)` */
    uint32_t (*count)(void *arg); /**< returns the number of lines now; required, not NULL */
    /** returns line `i`, without a newline, never NULL; required. The text must stay valid until the next call of `line`; the page wraps it */
    const char *(*line)(void *arg, uint32_t i);
    void *arg; /**< passed to both calls */
} dk_chooser_lines;

/** The smallest `size` that `dk_chooser_lines` can have. */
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

/** The state of the view. You own the memory: keep it in static memory. Do not read or change its fields. Set it up with `dk_chooser_view_attach`. */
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

/**
 * Does the work of `dk_chooser_view_attach`, which you call instead.
 * @param v your view state; the call clears its first `size` bytes
 * @param view your open screen, from `dk_ui_view_open`
 * @param title the title of the slot list; the call copies it (31 characters at most)
 * @param size the size of your `dk_chooser_view` in bytes
 * @return 0; `DK_E_MISSING` when `v` is NULL; `DK_E_CONTRACT` when `size` is too small; `DK_E_NOMEM` when the cursor state cannot be made. The runtime logs a failure, and the other calls then do nothing
 * @since runtime 0.20.7
 */
int32_t dk_chooser_view_attach_sized(dk_chooser_view *v, dk_ui_view *view, const char *title,
                                     uint32_t size);

/**
 * Sets up the view on your open screen. The slot level shows first.
 * @param v your view state
 * @param view your open screen, from `dk_ui_view_open`
 * @param title the title of the slot list; the call copies it (31 characters at most)
 * @return 0, or a negative `DK_E_*` code (see `dk_chooser_view_attach_sized`)
 * @since runtime 0.20.7
 */
static inline int32_t dk_chooser_view_attach(dk_chooser_view *v, dk_ui_view *view,
                                             const char *title)
{
    return dk_chooser_view_attach_sized(v, view, title, (uint32_t)sizeof(dk_chooser_view));
}
/**
 * Gives a level its rows and functions. The view keeps the pointers, so both structs must be in static memory. The cursor of the level stays.
 * When the `size` of `rows` or `events` is too small, the call logs it and changes nothing.
 * @since runtime 0.20.7
 */
void dk_chooser_view_set_level(dk_chooser_view *v, int32_t level, const dk_chooser_rows *rows,
                               const dk_chooser_events *events);
/**
 * Shows a level with its cursor. The side panel and the INFO page close.
 * @since runtime 0.20.7
 */
void dk_chooser_view_show(dk_chooser_view *v, int32_t level);
/**
 * Sets the folder bar of the browser level. The call copies the text (39 characters at most).
 * @since runtime 0.20.7
 */
void dk_chooser_view_set_folder(dk_chooser_view *v, const char *text);
/**
 * Puts the cursor of a level on a row. It happens at the next draw. A row past the end gives the last row.
 * @since runtime 0.20.7
 */
void dk_chooser_view_select(dk_chooser_view *v, int32_t level, uint32_t row);
/**
 * Returns the row of the cursor of a level, or 0 when there is none.
 * @since runtime 0.20.7
 */
uint32_t dk_chooser_view_selected(dk_chooser_view *v, int32_t level);
/**
 * Sets the rows of the side panel and so opens it. Call it from the `panel_open` function. The call copies the texts.
 * At most `DK_CHOOSER_PANEL_ROWS` rows of 15 characters; more is cut. `n` 0 opens no panel.
 * @since runtime 0.20.7
 */
void dk_chooser_view_set_panel(dk_chooser_view *v, const char *const *texts, uint32_t n);
/**
 * Opens the INFO page. The view keeps the pointer, so `lines` must be in static memory. NO closes the page.
 * When the `size` of `lines` is too small, the call logs it and does nothing.
 * @since runtime 0.20.7
 */
void dk_chooser_view_set_info(dk_chooser_view *v, const dk_chooser_lines *lines);
/**
 * Draws the view into `canvas`. Call it from the `draw` callback of your screen.
 * @since runtime 0.20.7
 */
void dk_chooser_view_draw(dk_chooser_view *v, const dk_canvas *canvas);
/**
 * Gives a key or knob event to the view. Call it from the `input` callback of your screen.
 * @return 1 when the view used the event, else 0
 * @since runtime 0.20.7
 */
int32_t dk_chooser_view_input(dk_chooser_view *v, const dk_input_event *event);
#endif
