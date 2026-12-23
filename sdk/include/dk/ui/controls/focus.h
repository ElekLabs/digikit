/* <dk/ui/controls/focus.h>: the focus chain of one view (docs/design/design-system.md, "Focus"). The module declares the focusable components of its view and routes every input event of the view through
   `dk_focus_route`; the behaviour is the dkcontrols crate (`Focus`, `CellPage`), linked once into the system package and called through the imports declared below (sdk/decl/imports/runtime.toml, `kind = "helper"`),
   so a module that calls one carries the runtime version that serves it (`since` of its import: an older runtime refuses the module at load). This header holds the state, the types and the docs.
   Hand-written; no allocation. Flashed code never includes it.

   Built now: the parameter page component (`dk_focus_add_cells`, the first user: tests/fixtures/modules/focus-page; mantra's knob page adopts it later), the list component (`dk_focus_add_list`; its draws are
   `dk_focus_list_draw` and `dk_focus_list_draw_plain` of <dk/ui/components/browser_list.h>), the side panel (`dk_focus_add_panel`; its draw is `dk_focus_panel_draw`) and the scroll view (`dk_focus_add_scroll`; its draw is `dk_focus_scroll_page_draw`),
   the last two with the sample chooser as their first user. The other components of the dkcontrols crate (dialog, text field, track toggle) join the same state and `dk_focus_route` with their own
   `dk_focus_add_*` import and their own kind and action codes, appended to the ones below. The module gives the focus to a panel or a page with `dk_focus_set` and takes it back on the action that asks for it.

   Order of handling (section 16): the focused component's behaviour (`dk_focus_route`), then the module's own handler, then the view pool's defaults.

   - State: the caller owns a fixed-size `dk_focus`; `dk_focus_init` writes its `size` and `version` and the behaviour's empty state; every other call checks both and refuses a state that `dk_focus_init` did not write.
   - Growth rule: the state is the Rust `Focus` and may grow (a `FOCUS_WORDS` that grows changes `DK_FOCUS_WORDS` and so `sizeof (dk_focus)`). A module is built with the struct of its header, and the header's
     `dk_focus_init` passes that size to the runtime (`dk_focus_init_sized`), which writes nothing and logs `dk_focus size` when it is smaller than the state it needs. A change of `FOCUS_WORDS` must
     also raise the `since` of every `dk_focus_*` import in sdk/decl/imports/runtime.toml, so an older module on a newer runtime (the one whose struct is too small) is refused at load and the init refusal is only
     the net under it; a newer module on an older runtime is refused at load for the same `since`. The assembly seam test checks the floor (`a_focus_that_grows_raises_the_since_of_every_dk_focus_import`).
   - Refusal: a null pointer, a state that was not initialised, a bad argument, or a cell the behaviour cannot step is logged as a warning event of the module (`dk_focus ...`, with a detail value) and changes nothing: the
     call returns `DK_FOCUS_NONE`, 0 or "not handled". There is no silent no-op: it is in the log. A refusal inside `dk_focus_peeked_cell` or `dk_focus_cells_page`, which a module calls in `draw`, is logged once
     per draw (the view pool redraws every pass): a module that sees it fixes the state it passed; the log is not rate limited (the same as `dk_ui_style_refused` of the style structs).
   - Time: the glue reads the block clock `dk_time_blocks()` itself. The knob motions settle from the difference of two readings, so a module passes no time and calls no tick. The view pool redraws every open view
     once per UI pass, so a value peek that ended shows in the next frame with no event and no `tick` of the view (`dk_focus_peeked_cell` reads the clock like `dk_focus_route`).
   - Chords: the focus pushes the chords of the focused component to the view pool (`dk_ui_view_set_chords`, <dk/platform/ui.h>) whenever the focused component changes: in `dk_focus_init` (the empty list), when the first
     component is added, and on every move of the focus. While a component has the focus, a shortcut does not fire on a key that component acts on, and none fires under a modal component (a dialog). The lists are static
     data of the system package (the dkcontrols `CHORDS`), so a module keeps nothing for them. A push the pool refuses (the view is not open) is logged as `dk_focus chords` and changes nothing else.
   - What a component does not take goes on to the module's handler and the pool's defaults as before. */
#ifndef DK_UI_CONTROLS_FOCUS_H
#define DK_UI_CONTROLS_FOCUS_H
#include <dk/shared/keys.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>
#include <dk/ui/gen/focus_words.h>
#include <stdint.h>

/* The types of the list draws below, made by <dk/ui/components/browser_list.h>. */
struct dk_browser_view;
struct dk_browser_list_style;

/** Limits of the focus chain, fixed by the Rust owner. */
enum {
    DK_FOCUS_VERSION = 1,   /**< the version of `dk_focus` this header describes */
    DK_FOCUS_PAGE_KEYS = 6, /**< the parameter page keys (the Rust `PAGE_KEYS`) */
    DK_FOCUS_NO_PAGE_KEY =
        DK_FOCUS_PAGE_KEYS, /**< `own_page_key` of `dk_focus_add_cells` for a page that handles no page key */
};

/** What a call returns for a component or cell that is not there, and for a refused call. */
enum { DK_FOCUS_NONE = -1 };

/** The state of one view's focus chain. Caller-owned, opaque: initialise with `dk_focus_init`, then only through the verbs. It is the Rust `Focus` (`DK_FOCUS_WORDS` words, generated into
    <dk/ui/gen/focus_words.h> from `FOCUS_WORDS` in packages/dkcontrols/src/focus.rs and checked against the 32-bit layout by `tools/nx/check-focus-words.mjs`) and the view it was given: 540 bytes on ColdFire. */
typedef struct dk_focus {
    uint16_t
        size; /**< written by `dk_focus_init`: the bytes of this struct the glue uses (the Rust state; `dk_focus_init` refuses a struct smaller than that, so it is no more than `sizeof (dk_focus)`) */
    uint16_t version; /**< `DK_FOCUS_VERSION`, written by `dk_focus_init` */
    dk_ui_view *view; /**< private: the view `dk_focus_init` was given, the one the chords go to */
    uint32_t words[DK_FOCUS_WORDS]; /**< private: the Rust `Focus` */
} dk_focus;

/** One component of a focus, by the order it was added (0 for the first). */
typedef int32_t dk_component;

/** The kind of a component, and so of the action it reports. */
typedef enum dk_component_kind {
    DK_COMPONENT_CELLS = 1,
    DK_COMPONENT_LIST = 2,
    DK_COMPONENT_PANEL = 3, /**< a side panel: rows beside a list (the file menu, an action list) */
    DK_COMPONENT_SCROLL = 4, /**< a read-only page that is taller than the screen (INFO text) */
} dk_component_kind;

/** The feel of a cell's encoder, beside the stock `DK_ROW_*` roles (<dk/page/gen/page_consts.h>): three digikit defaults that have no stock role yet (design-system.md section 16, item 3).
    The units of a cell follow its feel (one rule, so the two cannot be mixed): a `DK_ROW_*` role keeps `min`, `max` and `value` in module words (the knob unit times 256, as the stock rows do); a `DK_FEEL_*` keeps them
    in plain integers. The three digikit feels have no dead zone at rest: the first detent of a resting knob steps. A stock role takes its curve from the device's feel table, the one the machine rows use. */
enum {
    DK_FEEL_DETENT =
        0x100, /**< a small number: one step per detent, four pushed (`TurnCurve::detent`) */
    DK_FEEL_CHOICE =
        0x101, /**< a choice: one step per three detents, pushed or not (`TurnCurve::choice(3)`) */
    DK_FEEL_SWITCH =
        0x102, /**< a two-state switch: one detent right is on, one left is off (`TurnCurve::switch()`) */
};

/** One cell of a parameter page as the module shows it now. The module owns `value`; the behaviour only proposes a new one. */
typedef struct dk_cell {
    uint32_t
        is_choice; /**< 0 a number from `min` to `max`, 1 a choice of `max + 1` labels (2 to 16; `min` is 0) */
    int32_t min; /**< the lowest value of a number */
    int32_t max; /**< the highest value of a number, or the last choice */
    int32_t
        value; /**< the value now, a whole int32 in the units of the feel (see `DK_FEEL_DETENT`) */
    uint32_t
        feel; /**< a `DK_ROW_*` role or a `DK_FEEL_*`; any other value is refused. Read on every event, so the range may pick the feel of the moment (a density of 16 or 128: `DK_FEEL_DETENT` or
                   a role): that choice is the module's, made in `cell`, not state of the component. A cell whose range (`max - min`, above 0) is smaller than one step of its feel's unit (a `DK_ROW_*` role steps 256, so
                   0 to 15 would jump to the end on the first detent) is refused in `dk_focus_add_cells` for the cells there are then, and in `dk_focus_route` for a range that changed since (nothing changes) */
} dk_cell;

/** The cells of a parameter page, read on every event: nothing of them is copied, so the count and the kinds may change while the page is open. Both callbacks are required. */
typedef struct dk_cells {
    void *arg;                                             /**< passed to both calls */
    uint32_t (*count)(void *arg);                          /**< how many cells there are now */
    void (*cell)(void *arg, uint32_t index, dk_cell *out); /**< fills cell `index`, below `count` */
} dk_cells;

/** What a component reported, one code per variant of the Rust action enums of the dkcontrols crate (`Unhandled` is `dk_route.handled == 0`). Payload in `arg0` and `arg1`. Codes are appended, never changed. */
typedef enum dk_focus_action {
    DK_FOCUS_NO_ACTION = 0,
    DK_FOCUS_CELLS_CHANGED =
        1, /**< cells: `arg0` the cell, `arg1` its new value (the module writes it, and may refuse) */
    DK_FOCUS_CELLS_PAGE_CHANGED = 2,
    DK_FOCUS_CELLS_PAGE_KEY = 3, /**< cells: `arg0` 1 next page, 2 peek start, 3 peek end */
    DK_FOCUS_CELLS_CONSUMED = 4,
    DK_FOCUS_LIST_MOVED = 5,  /**< list: the cursor moved to another row; draw to show it */
    DK_FOCUS_LIST_PICKED = 6, /**< list: YES or the level push on a row; `arg0` is the row */
    DK_FOCUS_LIST_BACK = 7,   /**< list: NO on a tap; the module closes the view */
    DK_FOCUS_LIST_CONSUMED =
        8, /**< list: the list took the key and nothing changed (an end of the list, a repeat or a release, LEFT or RIGHT that repeats) */
    DK_FOCUS_LIST_ADJUSTED =
        9, /**< list: LEFT or RIGHT pressed on a row; `arg0` is the signed amount (below 0 for LEFT, above 0 for RIGHT). Open a panel on it */
    DK_FOCUS_PANEL_MOVED = 10,  /**< panel: the cursor moved to another row; draw to show it */
    DK_FOCUS_PANEL_PICKED = 11, /**< panel: YES or the level push on a row; `arg0` is the row */
    DK_FOCUS_PANEL_LEAVE =
        12, /**< panel: it asks to close (NO, or the arrow that points back to the list); give the focus back with `dk_focus_set` */
    DK_FOCUS_PANEL_CONSUMED = 13, /**< panel: the panel took the key and nothing changed */
    DK_FOCUS_SCROLL_MOVED = 14,   /**< scroll: the page moved; draw to show it */
    DK_FOCUS_SCROLL_BACK = 15, /**< scroll: NO on a tap; close the page and give the focus back */
    DK_FOCUS_SCROLL_CONSUMED = 16, /**< scroll: the page took the key and nothing changed */
} dk_focus_action;

/** What `dk_focus_route` did with an event. */
typedef struct dk_route {
    uint32_t
        handled; /**< 1 when the focused component took the event; 0 and the rest zero when it did not */
    dk_component component; /**< which component took it */
    uint32_t kind;          /**< its `dk_component_kind` */
    uint32_t action;        /**< a `dk_focus_action` of that kind */
    int32_t arg0;           /**< the action's first value, else 0 */
    int32_t arg1;           /**< the action's second value, else 0 */
} dk_route;

/** What the module's own memory gives `dk_focus_route`, whichever component has the focus. The focus keeps no pointer to module memory (immediate mode), so the sources come with every call. Make it with
    `dk_focus_sources_make`, which writes `size`. A `size` below the first version is refused: the call is logged and the event is not handled, before any other field is read. A field that a newer header
    appends reads as absent for a module built with an older one. A source that the focused component needs and that is NULL is refused too. */
typedef struct dk_focus_sources {
    uint32_t
        size; /**< `sizeof (dk_focus_sources)` of the header the module was built with: written by `dk_focus_sources_make` */
    const dk_cells *cells; /**< the cells of a cells component; NULL for a focus with none */
    const struct dk_browser_view *
        rows; /**< the rows of a list component (<dk/ui/components/browser_list.h>); NULL for a focus with none */
} dk_focus_sources;

/** The one constructor of `dk_focus_sources`. Pass NULL for a source that no component of the focus needs. */
static inline dk_focus_sources dk_focus_sources_make(const dk_cells *cells,
                                                     const struct dk_browser_view *rows)
{
    dk_focus_sources sources;
    sources.size = (uint32_t)sizeof(dk_focus_sources);
    sources.cells = cells;
    sources.rows = rows;
    return sources;
}

/* `dk_chord`, the list of chords one component acts on, is declared in <dk/platform/ui.h> with `dk_ui_view_set_chords`, the call this header's focus makes to push them. */

/** The import behind `dk_focus_init`: `size` is the bytes of the caller's `dk_focus` (what its header was built with). Refused, nothing written and logged, on a null `focus` or a `size` below what the runtime's
    state needs. Call `dk_focus_init`, which cannot pass a wrong size. */
void dk_focus_init_sized(dk_focus *focus, dk_ui_view *view, uint32_t size);

/** Make `focus` an empty focus for `view`: writes the size and version and the empty state, and keeps `view`. Safe to repeat. Refused (logged, nothing written) on a null `focus`, and on a `dk_focus`
    of this header that is smaller than the runtime's state (a module built against an older header on a newer runtime: see the growth rule above). */
static inline void dk_focus_init(dk_focus *focus, dk_ui_view *view)
{
    dk_focus_init_sized(focus, view, (uint32_t)sizeof(dk_focus));
}

/** Declare a parameter page of cells (the cells come with each `dk_focus_route` too). The first component added has the focus. The cells there are now are checked here: one that cannot be read (a callback that
    is missing, `is_choice` not 0 or 1, a choice of other than 2 to 16 labels, an unknown `feel`) or whose range (`max - min`, above 0) is smaller than one step of its feel's unit is refused now, with its index in
    the log, and not at the first turn of its knob. With `own_page_key` below `DK_FOCUS_PAGE_KEYS` the page also handles its parameter page key (a tap cycles, a hold peeks); `DK_FOCUS_NO_PAGE_KEY` leaves the
    parameter page keys to the view pool, which closes the page and passes them on. Refused when the focus is full, when `cells` is NULL or `own_page_key` is above `DK_FOCUS_NO_PAGE_KEY`; the focus is then as it was.
    @return the component, or `DK_FOCUS_NONE` when refused */
dk_component dk_focus_add_cells(dk_focus *focus, uint32_t own_page_key, const dk_cells *cells);

/** Step 1 of the routing order: offer `event` to the focused component. `sources` is read for the kind of component that has the focus (a cells component reads `sources->cells`): a NULL `sources`, a `size`
    below the first version and a missing source the focused component needs are refused, and the event is not handled. A cell that cannot be read, or whose range cannot fit its feel, is refused: the event is not
    handled and nothing changes. Encoders A to D turn cells 0 to 3 of the page shown, LEFT and RIGHT move the pages, PAGE, YES and NO are not handled (the module's, then the pool's). Fills `out` on every call;
    `out->handled` is 0 when the module's own handler is next. */
void dk_focus_route(dk_focus *focus, const dk_input_event *event, const dk_focus_sources *sources,
                    dk_route *out);

/** Declare the list of the view. The view has one list: a second call is refused. The list reads its rows from `dk_focus_sources.rows` on every `dk_focus_route`; the cursor, the window and the knob motion are
    the focus's, so the module keeps no cursor. The first component added has the focus. A refusal is logged and the focus stays as it was.
    @return the component, or `DK_FOCUS_NONE` when refused */
dk_component dk_focus_add_list(dk_focus *focus);

/** The row the cursor of the list `list` is on. The call first checks the cursor against `rows` as they are now. A cursor past the last row moves to the last row. A cursor on a header moves to the nearest row
    that can be selected. Use it to act on the row after `DK_FOCUS_LIST_PICKED`, or in `draw`.
    @param rows the rows now, made by `dk_browser_view_make`
    @return the row, or 0 when the call is refused */
uint32_t dk_focus_list_selected(dk_focus *focus, dk_component list,
                                const struct dk_browser_view *rows);

/** Put the cursor of the list `list` on `row` of `rows`. A `row` that cannot be selected (a header) gives the nearest row after it that can. The window follows. Call it when your rows change and the
    cursor must stay on one of them, for example after a sort.
    @param rows the rows now, made by `dk_browser_view_make`
    @param row the row to select */
void dk_focus_list_select(dk_focus *focus, dk_component list, const struct dk_browser_view *rows,
                          uint32_t row);

/** Declare a side panel of the view: a list of text rows beside the main list, with its own cursor, its own window and the keys of a list. The panel has no focus until the module gives it
    one (`dk_focus_set`), usually when the list reports `DK_FOCUS_LIST_ADJUSTED`; which panel is open is which component has the focus. NO and the arrow that points back to the list report
    `DK_FOCUS_PANEL_LEAVE`. The texts are the module's: it gives the count with `dk_focus_panel_show` and draws them (`dk_focus_panel_draw`, <dk/ui/components/side_panel.h>). A refusal is logged and the
    focus stays as it was.
    @param side 0 for a panel at the left edge (`DK_PANEL_SIDE_LEFT`), 1 for the right edge
    @return the component, or `DK_FOCUS_NONE` when refused (a bad side, a full focus) */
dk_component dk_focus_add_panel(dk_focus *focus, uint32_t side);

/** The panel `panel` shows `count` rows with the cursor on `row` (kept in range). Safe to repeat. Call it when the panel opens. */
void dk_focus_panel_show(dk_focus *focus, dk_component panel, uint32_t count, uint32_t row);

/** Declare a read-only page that is taller than the screen (INFO text). UP and DOWN move it a row, with FUNC a page, the level knob by the list's feel; NO on a tap reports
    `DK_FOCUS_SCROLL_BACK`. The text and the rows are drawn by `dk_focus_scroll_page_draw` (<dk/ui/components/scroll_page.h>). It has no focus until the module gives it one (`dk_focus_set`).
    @return the component, or `DK_FOCUS_NONE` when refused (a full focus) */
dk_component dk_focus_add_scroll(dk_focus *focus);

/** The page of `scroll` goes back to its first row. Call it when the page opens with new text. Safe to repeat. */
void dk_focus_scroll_to_top(dk_focus *focus, dk_component scroll);

/** Give the component `component` the focus: its chords go to the view pool. Refused (logged) for a component that does not exist. Safe to repeat. */
void dk_focus_set(dk_focus *focus, dk_component component);

/** The component that has the focus, or `DK_FOCUS_NONE` when the focus has no component. */
dk_component dk_focus_focused(dk_focus *focus);

/** The cell the cells component `component` shows its value for instead of its label (the cell turned last, until its knob has been still for 4 s of the block clock), or `DK_FOCUS_NONE`, for the `count` cells there are
    now (none when its cell is gone). Call it in `draw`: it reads the clock, so the end of a peek shows with no event. */
int32_t dk_focus_peeked_cell(dk_focus *focus, dk_component component, uint32_t count);

/** The page of cells a cells component shows (0 for the first), for the `count` cells there are now (pulled back when the cells shrank, even with no event since). Call it in `draw`. */
uint32_t dk_focus_cells_page(dk_focus *focus, dk_component component, uint32_t count);

/**
 * Draws the list that a focus serves (`dk_focus_add_list`) in `c`. The cursor is the focus's: the draw reads it, so the module sets no `cursor`. The draw tells the focus how many rows the box holds, and
 * a FUNC move steps by that number. Call it in `draw`. An import of the system package.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make` (<dk/ui/components/browser_list.h>); its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_stock` (<dk/ui/components/browser_list.h>); NULL for the stock style
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const struct dk_browser_view *rows,
                            const struct dk_browser_list_style *style);

/**
 * Draws the list that a focus serves as plain rows in `c`, the look of the stock sample browser (finding 234 [D]): compact rows at pitch 8, the cursor row inverted, each row `left`, the name and `right`
 * (kept at the right edge) in aligned columns, and the scroll bar at the right edge when there are more rows than the box holds. The window follows the cursor: the rows scroll by one at the edge of
 * the box, and a FUNC move steps by the rows the box holds (the draw tells the focus). The cursor, the window and the knob are the focus's, as in `dk_focus_list_draw`. An empty list draws `rows->empty`
 * centred. The title and the folder bar are the screen's. An import of the system package.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make` (<dk/ui/components/browser_list.h>); its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_plain` (<dk/ui/components/browser_list.h>); NULL for the plain style
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_list_draw_plain(const dk_canvas *c, dk_focus *focus, dk_component list,
                                  const struct dk_browser_view *rows,
                                  const struct dk_browser_list_style *style);

/**
 * Draws the side panel that a focus serves (`dk_focus_add_panel`), open, over the list box `c`. The cursor and the window are the focus's, so the module keeps none. The draw tells the focus how many
 * rows the panel holds, and a FUNC move steps by that number. Call it in `draw` while the panel has the focus. An import of the system package.
 * @param c the list box; NULL draws nothing
 * @param focus the view's focus
 * @param panel the component `dk_focus_add_panel` returned
 * @param side the box edge the panel is on: 0 left, 1 right (`dk_panel_side` of <dk/ui/components/side_panel.h>)
 * @param items the item texts: `count` of them (the module's; `dk_focus_panel_show` gave the count to the focus)
 * @param count the items in all
 * @param style the measurements, made by `dk_side_panel_style_stock`; NULL for the stock style
 * @return the item rows the panel holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_panel_draw(const dk_canvas *c, dk_focus *focus, dk_component panel, uint32_t side,
                             const char *const *items, uint32_t count, const void *style);

/**
 * Draws a text page in `c`, which is its box, below the screen's title bar, from the first row of the scroll component of a focus (`dk_focus_add_scroll`). Tells the focus how many rows the text has when
 * wrapped and how many the box holds, so the page rests with its last row at the bottom. An import of the system package (<dk/ui/components/scroll_page.h> has the drawing without a focus).
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param scroll the component `dk_focus_add_scroll` returned
 * @param text the lines, each ended by a newline ('\n'); NULL draws nothing
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const char *text);
#endif
