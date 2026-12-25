/**
 * @file dk/ui/controls/focus.h
 *
 * A focus gives the key and encoder events of a view to one component, and keeps the state of that component.
 *
 * Use it for a view with a page of parameter cells or with a list. You give the memory for a `dk_focus`, add the component, and give your cells or rows with each event.
 * For each event, call `dk_focus_route` first. When `handled` is 0, handle the event in your module.
 *
 * Limits: the component that you add first gets all events, and a module cannot move the focus to another component. A focus has at most 4 components and one list.
 * While a component has the focus, the shortcuts do not use the keys that the component uses. A refused call changes nothing and logs a `dk_focus` or `dk_cell` warning with a value.
 */
#ifndef DK_UI_CONTROLS_FOCUS_H
#define DK_UI_CONTROLS_FOCUS_H
/* For maintainers: the design is docs/design/design-system.md, "Focus". The behaviour is the dkcontrols crate (`Focus`, `CellPage`, `ListCursor`), linked once into the system package through the
   imports in sdk/decl/imports/runtime.toml (`kind = "helper"`); `DK_FOCUS_WORDS` is generated (tools/nx/check-focus-words.mjs). Flashed code never includes this header.
   Other components (dialog, text field, track toggle) join with their own `dk_focus_add_*` import, kind and action codes. The panel and scroll components are used only inside the package (the chooser view).
   State growth: `dk_focus` holds the Rust `Focus`, so `DK_FOCUS_WORDS` may grow only with a MINOR of the runtime; `dk_focus_init_sized` refuses a smaller struct as a second guard.
   Chords: every change of the focused component pushes its chord list to the view pool (`dk_ui_view_set_chords`). Knob motions read the block clock, so a module passes no time. */
#include <dk/shared/keys.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>
#include <dk/ui/gen/focus_words.h>
#include <stdint.h>

/* The types of the list draws below, made by <dk/ui/components/browser_list.h>. */
struct dk_browser_view;
struct dk_browser_list_style;

/** The version of the focus state, and the limits of the parameter page keys. */
enum {
    DK_FOCUS_VERSION = 1,   /**< the version of `dk_focus` that this header describes */
    DK_FOCUS_PAGE_KEYS = 6, /**< the number of parameter page keys */
    DK_FOCUS_NO_PAGE_KEY =
        DK_FOCUS_PAGE_KEYS, /**< `own_page_key` of `dk_focus_add_cells` for a page that handles no page key */
};

/** What a call returns for a component or cell that is not there, and for a refused call. */
enum { DK_FOCUS_NONE = -1 };

/** The focus state of one view. Your module gives the memory (540 bytes on the device). Set it up with `dk_focus_init`, then change it only with the `dk_focus_*` functions. */
typedef struct dk_focus {
    uint16_t size;                  /**< set by `dk_focus_init`; do not change it */
    uint16_t version;               /**< set by `dk_focus_init`; do not change it */
    dk_ui_view *view;               /**< private */
    uint32_t words[DK_FOCUS_WORDS]; /**< private */
} dk_focus;

/** The number of a component of a focus, in the order that you added it. The first is 0. */
typedef int32_t dk_component;

/** The kind of a component, and so of the action that it reports. */
typedef enum dk_component_kind {
    DK_COMPONENT_CELLS = 1,  /**< A parameter page of cells. */
    DK_COMPONENT_LIST = 2,   /**< A list of rows with a cursor. */
    DK_COMPONENT_PANEL = 3,  /**< A side panel: rows beside a list, for example a file menu. */
    DK_COMPONENT_SCROLL = 4, /**< A read-only page that is taller than the screen. */
} dk_component_kind;

/** How the knob of a cell turns, when you use no `DK_ROW_*` role (<dk/page/gen/page_consts.h>). The `min`, `max` and `value` of such a cell are plain numbers. The first click of a resting knob steps. */
enum {
    DK_FEEL_DETENT =
        0x100, /**< a small number: one step for each click, four while you push the knob */
    DK_FEEL_CHOICE =
        0x101, /**< a choice: one step for each three clicks, also while you push the knob */
    DK_FEEL_SWITCH = 0x102, /**< an on/off switch: one click right is on, one click left is off */
};

/** One parameter cell as it is now. The focus reads it on each event and does not change your value: on `DK_FOCUS_CELLS_CHANGED`, store the new value yourself. */
typedef struct dk_cell {
    uint32_t
        is_choice; /**< 0: a number from `min` to `max`. 1: a choice of `max + 1` labels (2 to 16), with `min` 0 */
    int32_t min; /**< the lowest value of a number */
    int32_t max; /**< the highest value of a number, or the number of the last label */
    int32_t
        value; /**< the value now, in the units of the feel; for a `DK_ROW_*` role it is in knob units times 256 */
    uint32_t
        feel; /**< how the knob turns the cell: a `DK_ROW_*` role or a `DK_FEEL_*`; other values are refused. The range (`max - min`) must be 0 or at least one step of the feel (256 for a `DK_ROW_*` role).
                   For example, a range of 0 to 15 needs a `DK_FEEL_*`. The focus reads the feel on each event, so it can change with the range */
} dk_cell;

/** Your cells of a parameter page. The focus calls these functions on each event and copies nothing, so the number and the type of the cells can change. Both functions are required. */
typedef struct dk_cells {
    void *arg;                    /**< given to both functions */
    uint32_t (*count)(void *arg); /**< returns the number of cells now */
    void (*cell)(void *arg, uint32_t index,
                 dk_cell *out); /**< writes cell `index` (below the count) into `out` */
} dk_cells;

/** The action that a component reports, in `dk_route.action`. The values are in `arg0` and `arg1`. */
typedef enum dk_focus_action {
    DK_FOCUS_NO_ACTION = 0, /**< No action. */
    DK_FOCUS_CELLS_CHANGED =
        1, /**< Cells: a knob changed a value. `arg0` is the cell and `arg1` is the new value. The module writes the value, or keeps the old one. */
    DK_FOCUS_CELLS_PAGE_CHANGED = 2, /**< Cells: the page of cells changed. */
    DK_FOCUS_CELLS_PAGE_KEY =
        3, /**< Cells: the parameter page key of this page. `arg0` is 1 for the next page, 2 to start a peek and 3 to end it. */
    DK_FOCUS_CELLS_CONSUMED = 4, /**< Cells: the component took the event and nothing changed. */
    DK_FOCUS_LIST_MOVED = 5,     /**< List: the cursor moved to another row. Draw to show it. */
    DK_FOCUS_LIST_PICKED = 6,    /**< List: YES or the level push on a row. `arg0` is the row. */
    DK_FOCUS_LIST_BACK = 7,      /**< List: a tap of NO. The module closes the view. */
    DK_FOCUS_LIST_CONSUMED =
        8, /**< List: the list took the key and nothing changed, for example at the end of the list. */
    DK_FOCUS_LIST_ADJUSTED =
        9, /**< List: the first press of LEFT or RIGHT on a row. `arg0` is below 0 for LEFT and above 0 for RIGHT. Open a panel on the row. */
    DK_FOCUS_PANEL_MOVED = 10,  /**< Panel: the cursor moved to another row. Draw to show it. */
    DK_FOCUS_PANEL_PICKED = 11, /**< Panel: YES or the level push on a row. `arg0` is the row. */
    DK_FOCUS_PANEL_LEAVE =
        12, /**< Panel: NO, or the arrow key that points to the list. Give the focus back to the list. */
    DK_FOCUS_PANEL_CONSUMED = 13, /**< Panel: the panel took the key and nothing changed. */
    DK_FOCUS_SCROLL_MOVED = 14,   /**< Scroll page: the page moved. Draw to show it. */
    DK_FOCUS_SCROLL_BACK =
        15, /**< Scroll page: a tap of NO. Close the page and give the focus back. */
    DK_FOCUS_SCROLL_CONSUMED = 16, /**< Scroll page: the page took the key and nothing changed. */
} dk_focus_action;

/** The result of `dk_focus_route`. */
typedef struct dk_route {
    uint32_t
        handled; /**< 1: the component used the event. 0: it did not, and the other members are 0 */
    dk_component component; /**< the component that used it */
    uint32_t kind;          /**< the `dk_component_kind` of that component */
    uint32_t action;        /**< a `dk_focus_action`, which tells what `arg0` and `arg1` mean */
    int32_t arg0;           /**< the first value of the action, or 0 */
    int32_t arg1;           /**< the second value of the action, or 0 */
} dk_route;

/** Your data for one `dk_focus_route` call. Make it with `dk_focus_sources_make`. The focus keeps no pointer to it. */
typedef struct dk_focus_sources {
    uint32_t
        size; /**< set by `dk_focus_sources_make`; do not change it. When it is too small, the route call logs a warning and does not handle the event */
    const dk_cells *cells; /**< your cells, for a cells component; NULL if you have none */
    const struct dk_browser_view
        *rows; /**< your rows, for a list component; NULL if you have none */
} dk_focus_sources;

/**
 * Returns a `dk_focus_sources` with these pointers. Pass NULL for the one that your component does not use.
 * @param cells your cells, or NULL
 * @param rows your rows, or NULL
 * @return the sources
 */
static inline dk_focus_sources dk_focus_sources_make(const dk_cells *cells,
                                                     const struct dk_browser_view *rows)
{
    dk_focus_sources sources;
    sources.size = (uint32_t)sizeof(dk_focus_sources);
    sources.cells = cells;
    sources.rows = rows;
    return sources;
}

/* `dk_chord` is in <dk/platform/ui.h> with `dk_ui_view_set_chords`. */

/**
 * The function behind `dk_focus_init`. Call `dk_focus_init`, which passes the correct size.
 * @param focus your memory
 * @param view the view of the focus
 * @param size the size of your `dk_focus` in bytes
 * @since runtime 0.20.3
 */
void dk_focus_init_sized(dk_focus *focus, dk_ui_view *view, uint32_t size);

/**
 * Makes `focus` an empty focus for `view`. Call it after the view is open and before the other `dk_focus_*` calls. A second call removes all components.
 * The call is refused when `focus` is NULL, or when your `dk_focus` is smaller than the runtime needs. In the second case, build your module again with the new headers.
 * @param focus your memory
 * @param view the view of the focus
 * @since runtime 0.20.3
 */
static inline void dk_focus_init(dk_focus *focus, dk_ui_view *view)
{
    dk_focus_init_sized(focus, view, (uint32_t)sizeof(dk_focus));
}

/**
 * Adds a parameter page of cells. Encoders A to D turn the four cells of a page. When there is more than one page, LEFT and RIGHT change the page.
 * With `own_page_key` below `DK_FOCUS_PAGE_KEYS`, the component also reports that parameter page key: a tap asks for the next page, and a hold starts a peek.
 * With `DK_FOCUS_NO_PAGE_KEY`, the parameter page keys close the view and go to the screen below.
 * The call checks the cells at once. It is refused when the focus is full or a cell is not valid. It is also refused when `own_page_key` is too large, or when `cells` or one of its functions is NULL. The log gives the number of the cell.
 * @param focus the focus of the view
 * @param own_page_key the parameter page key of this page (0 to 5), or `DK_FOCUS_NO_PAGE_KEY`
 * @param cells your cells; give them again with each `dk_focus_route` call
 * @return the component, or `DK_FOCUS_NONE` when the call is refused
 * @since runtime 0.20.3
 */
dk_component dk_focus_add_cells(dk_focus *focus, uint32_t own_page_key, const dk_cells *cells);

/**
 * Gives `event` to the component that has the focus. Call it first for each event.
 *
 * Cells: encoders A to D turn cells and E to H do nothing. LEFT and RIGHT change the page when there is more than one. YES, NO and PAGE are not handled.
 *
 * List: UP, DOWN and the level encoder move the cursor. FUNC with UP or DOWN moves it by the rows that the box holds. YES or a level push selects the row, and NO goes back. LEFT and RIGHT report `DK_FOCUS_LIST_ADJUSTED`.
 *
 * A refused call does not handle the event. For example, `sources` has no data for the component, or a cell is not valid.
 * @param focus the focus of the view
 * @param event the event
 * @param sources your cells or rows, from `dk_focus_sources_make`
 * @param out receives the result; the call fills it each time
 * @since runtime 0.20.3
 */
void dk_focus_route(dk_focus *focus, const dk_input_event *event, const dk_focus_sources *sources,
                    dk_route *out);

/**
 * Adds the list of the view. The focus keeps the cursor and the scroll position. Your rows come with each call. A second list is refused.
 * @param focus the focus of the view
 * @return the component, or `DK_FOCUS_NONE` when the call is refused
 * @since runtime 0.20.4
 */
dk_component dk_focus_add_list(dk_focus *focus);

/**
 * Returns the row of the cursor. The call first fits the cursor to `rows`. A cursor past the last row goes to the last row. A cursor on a header goes to the nearest other row.
 * @param focus the focus of the view
 * @param list the list component
 * @param rows your rows now, from `dk_browser_view_make`
 * @return the row, or 0 when the call is refused or there are no rows
 * @since runtime 0.20.4
 */
uint32_t dk_focus_list_selected(dk_focus *focus, dk_component list,
                                const struct dk_browser_view *rows);

/**
 * Moves the cursor to `row`, and scrolls the list so that the row shows. Call it when your rows change and the cursor must stay on one item, for example after a sort.
 * @param focus the focus of the view
 * @param list the list component
 * @param rows your rows now, from `dk_browser_view_make`
 * @param row the new row; a row past the end gives the last row, and a header gives the nearest row that is not a header
 * @since runtime 0.20.4
 */
void dk_focus_list_select(dk_focus *focus, dk_component list, const struct dk_browser_view *rows,
                          uint32_t row);

/**
 * Returns the cell that shows its value instead of its label. This is the cell that the user turned last, until 4 seconds after the turn ends. Call it in `draw`.
 * @param focus the focus of the view
 * @param component the cells component
 * @param count the number of cells now
 * @return the cell, or `DK_FOCUS_NONE` when no cell shows its value or the call is refused
 * @since runtime 0.20.3
 */
int32_t dk_focus_peeked_cell(dk_focus *focus, dk_component component, uint32_t count);

/**
 * Returns the page of cells to show. The first page is 0. Call it in `draw`.
 * @param focus the focus of the view
 * @param component the cells component
 * @param count the number of cells now
 * @return the page, or 0 when the call is refused
 * @since runtime 0.20.3
 */
uint32_t dk_focus_cells_page(dk_focus *focus, dk_component component, uint32_t count);

/**
 * Draws the list of a focus in the box `c`. The focus gives the cursor. Call it in `draw`.
 * Draw the list before the first event: until then, a move with FUNC steps by 5 rows.
 * @param c the box; NULL draws nothing
 * @param focus the focus of the view
 * @param list the component that `dk_focus_add_list` returned
 * @param rows your rows now, from `dk_browser_view_make`; the call does not use `rows->cursor`
 * @param style the measurements, from `dk_browser_list_style_stock`; NULL for the stock style
 * @return the number of rows that the box holds; 0 for an empty list or when nothing is drawn
 * @since runtime 0.20.4
 */
uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const struct dk_browser_view *rows,
                            const struct dk_browser_list_style *style);

#endif
