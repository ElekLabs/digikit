/* <dk/ui/controls/focus.h>: DRAFT FOR REVIEW, not built and not declared in sdk/decl yet. The runtime provider follows once the glue of #1220 lands.

   The focus chain of one view (docs/design/design-system.md, "Focus"): the module declares the focusable components of its view and which one has the focus, and
   routes every input event of the view through `dk_focus_route`. The behaviours (list cursor, dialog, text field, side panel, track toggle, parameter cells) are the
   dkcontrols crate; this file is the thin glue to it. Order of handling: the focused component's behaviour, then the module's own handler, then the view pool's defaults.

   Every function here is a package-side import (design-system.md section 16, "Where component code lives"): the behaviour and, for the parameter page, its draw live once in the
   system package; this header holds only the declaration, the types and the docs, so modules gain a runtime version floor and flashed code must not include it.

   Glue template (the #1220 review, with the agreed changes):
   - The caller owns a fixed-size state, `dk_focus`: the Rust `Focus` plus the view it pushes to (so a module calls `dk_focus_*` without repeating the view; the Rust verbs
     take the sink per call, the glue keeps the view and is that sink). `dk_focus_init` writes its `size` and `version` (u16 each), keeps the view and zeroes the rest; every other call checks both and
     faults loudly on a mismatch, a null pointer or a bad argument (no silent no-op, no stale output). A failing verb leaves the state as it was.
   - Verbs are `dk_focus_<verb>(&state, ...)`. Inputs are arguments, never flags in the state. Events are `const dk_input_event *` (<dk/platform/input_event.h>).
   - Push, not pull: `dk_focus_init` takes the view (`dk_ui_view *`, <dk/platform/ui.h>) and keeps it. At init, and whenever the focus changes (`add` of the first component,
     `set`, `next`, `previous`), the focus pushes the focused component's chords to the view pool with `dk_ui_view_set_chords(view, chords, count, modal)` (a call the shortcuts
     session adds to core/ui; declared by it, used here). The pool keeps the list and decides a press by it, without asking back. The lists are static for the package's lifetime
     (one table per component kind, built from the Rust `CHORDS`), so the pool keeps the pointer. `modal`: while that component has the focus no view or global shortcut fires
     (a confirm or choice window). In Rust the push is an effect passed in (`ChordSink`), so host tests check every push.
   - A key group: a chord names one exact key (`group` 0) or a key group (`group` 1: all TRIG keys, all page keys, all encoder clicks, all data encoders).
   - The contract (the pool decides on the press alone): a chord that acts on a release is listed with the press of that key, and the component takes that press; the release
     of a key goes to the component that took its press, even if the focus moved since, and a release whose press nobody took is unhandled. A behaviour takes every repeat and the
     release of a key it took on the press (a test over every component checks it). A release the pool synthesizes when a page closes with a key held has no TAP bit, and no component treats it as a tap.

   Rust to C (the provider maps, with a host test over fakes planned before it is built): a Rust `Option` becomes a sentinel (`DK_FOCUS_NONE`, -1 for a missing cell or
   index, 0 for no argument), a `Result` error becomes the loud fault of the verb (the state untouched), and each `*Action` enum of the dkcontrols crate becomes one
   `dk_focus_action` code with its payload in `arg0` and `arg1`. `Unhandled` is `handled == 0`, not a code. */
#ifndef DK_UI_CONTROLS_FOCUS_H
#define DK_UI_CONTROLS_FOCUS_H
#include <dk/shared/keys.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/gen/focus_words.h>
#include <stdint.h>

/** Limits of the focus chain, fixed by the Rust owner. */
enum {
    DK_FOCUS_VERSION = 1, /**< the version of `dk_focus` this header describes */
    DK_FOCUS_CAPACITY =
        4, /**< the most components of one focus (a const generic of the Rust `Focus`, 4 by default) */
    DK_FOCUS_TEXTS =
        1, /**< the most text components of one focus (the text lives beside the components, not in each place) */
    DK_FOCUS_TEXT = 24,     /**< the most bytes of a text component */
    DK_FOCUS_PAGE_KEYS = 6, /**< the parameter page keys (the Rust `PAGE_KEYS`) */
    DK_FOCUS_NO_PAGE_KEY =
        DK_FOCUS_PAGE_KEYS, /**< `own_page_key` of `dk_focus_add_cells` for a page that handles no page key */
};

/** The value `dk_focus_focused` returns for an empty focus. */
enum { DK_FOCUS_NONE = -1 };

/** The state of one view's focus chain. Caller-owned, opaque: initialise with `dk_focus_init`, then only through the verbs. It is the Rust `Focus` (`DK_FOCUS_WORDS` words, the one
    size, generated into <dk/ui/gen/focus_words.h> from `FOCUS_WORDS` in packages/dkcontrols/src/focus.rs and checked against the 32-bit layout by `tools/nx/check-focus-words.mjs`)
    and the view it pushes chords to: 4 + 4 + 532 = 540 bytes reserved on ColdFire (the Rust state there is 522). */
typedef struct dk_focus {
    uint16_t size;                  /**< bytes of this struct, written by `dk_focus_init` */
    uint16_t version;               /**< `DK_FOCUS_VERSION`, written by `dk_focus_init` */
    dk_ui_view *view;               /**< private: the view `dk_focus_init` was given */
    uint32_t words[DK_FOCUS_WORDS]; /**< private: the Rust `Focus` */
} dk_focus;

/** One component of a focus, by the order it was added (0 for the first). */
typedef int32_t dk_component;

/** The kind of a component, and so of the action it reports. */
typedef enum dk_component_kind {
    DK_COMPONENT_LIST = 1,
    DK_COMPONENT_DIALOG = 2,
    DK_COMPONENT_TEXT = 3,
    DK_COMPONENT_PANEL = 4,
    DK_COMPONENT_TOGGLE = 5,
    DK_COMPONENT_CELLS = 6,
} dk_component_kind;

/** The feel of a cell's encoder, beside the stock `DK_ROW_*` roles (<dk/page/gen/page_consts.h>): three digikit defaults that have no stock role yet (design-system.md section 16, item 3).
    The units of a cell follow its feel (one rule, no separate declaration, so the two cannot be mixed): a `DK_ROW_*` role keeps `min`, `max` and `value` in module words (the knob
    unit times 256, as the stock rows do); a `DK_FEEL_*` keeps them in plain integers. The three digikit feels have no dead zone at rest: the first detent of a resting knob steps. */
enum {
    DK_FEEL_DETENT =
        0x100, /**< a small number: one step per detent, four pushed (`TurnCurve::detent`) */
    DK_FEEL_CHOICE =
        0x101, /**< a choice: one step per three detents, pushed or not (`TurnCurve::choice(3)`) */
    DK_FEEL_SWITCH =
        0x102, /**< a two-state switch: one detent right is on, one left is off (`TurnCurve::switch()`) */
};

/** One cell of a parameter page as the module shows it now. The module owns `value`; the behaviour only proposes a new one. It matches the Rust `Cell`, with the feel as a role:
    C passes a `feel`, and the provider maps it to the `TurnCurve` through the one feel model (the table the rows use), so the curves are never written in C. */
typedef struct dk_cell {
    uint32_t
        is_choice; /**< 0 a number from `min` to `max`, 1 a choice of `max + 1` labels (2 to 16; `min` is 0) */
    int32_t min; /**< the lowest value of a number */
    int32_t max; /**< the highest value of a number, or the last choice */
    int32_t
        value; /**< the value now, a whole int32 in the units of the feel (see `DK_FEEL_DETENT`) */
    uint32_t
        feel; /**< a `DK_ROW_*` role or a `DK_FEEL_*`; any other value faults. Read on every event, so the range may pick the feel of the moment (a density of 16 or 128: `DK_FEEL_DETENT` or
                   a role): that choice is the module's, made in `cell`, not state of the component. A cell whose range (`max - min`, above 0) is smaller than one step of its feel's unit (a `DK_ROW_*` role steps 256, so
                   0 to 15 would jump to the end on the first detent) faults in `dk_focus_add_cells` for the cells there are then, and in `dk_focus_route` for a range that changed since (the Rust `CellAction::BadRange`, state untouched) */
} dk_cell;

/** The cells of a parameter page, read on every event: nothing of them is copied, so the count and the kinds may change while the page is open. */
typedef struct dk_cells {
    void *arg;                                             /**< passed to both calls */
    uint32_t (*count)(void *arg);                          /**< how many cells there are now */
    void (*cell)(void *arg, uint32_t index, dk_cell *out); /**< fills cell `index`, below `count` */
} dk_cells;

/** What a component reported, one code per variant of the Rust action enums of the dkcontrols crate (`Unhandled` is `dk_route.handled == 0`; named `DK_FOCUS_<component>_<action>`, so they cannot meet the `DK_ACTION_*` of <dk/platform/actions.h>). Payload in `arg0` and `arg1`. */
typedef enum dk_focus_action {
    DK_FOCUS_NO_ACTION = 0,
    DK_FOCUS_LIST_MOVED = 1,  /**< list: the cursor moved */
    DK_FOCUS_LIST_PICKED = 2, /**< list: `arg0` the row */
    DK_FOCUS_LIST_BACK = 3,
    DK_FOCUS_LIST_ADJUSTED = 4, /**< list: `arg0` the signed amount */
    DK_FOCUS_LIST_CONSUMED = 5,
    DK_FOCUS_DIALOG_MOVED = 6, /**< dialog: `arg0` the entry */
    DK_FOCUS_DIALOG_STEPS =
        7, /**< dialog: `arg0` and `arg1` are steps (`DK_DIALOG_STEP(kind, value)`; 0 for none) */
    DK_FOCUS_DIALOG_SWALLOWED = 8,
    DK_FOCUS_TEXT_EDITED = 9,
    DK_FOCUS_TEXT_FINISHED = 10, /**< text: `arg0` 1 when the call is done */
    DK_FOCUS_TEXT_CANCELLED = 11,
    DK_FOCUS_TEXT_OPEN_PICKER = 12,
    DK_FOCUS_TEXT_IGNORED = 13,
    DK_FOCUS_PANEL_OPEN = 14, /**< panel: `arg0` 0 left, 1 right */
    DK_FOCUS_PANEL_BACK_TO_MAIN = 15,
    DK_FOCUS_PANEL_CLOSE = 16,
    DK_FOCUS_PANEL_IGNORED = 17,
    DK_FOCUS_TOGGLE_TOGGLE = 18, /**< toggle: `arg0` the track */
    DK_FOCUS_TOGGLE_PAGE_CHANGED = 19,
    DK_FOCUS_TOGGLE_CONSUMED = 20,
    DK_FOCUS_CELLS_CHANGED =
        21, /**< cells: `arg0` the cell, `arg1` its new value (the module writes it, and may refuse) */
    DK_FOCUS_CELLS_PAGE_CHANGED = 22,
    DK_FOCUS_CELLS_PAGE_KEY = 23, /**< cells: `arg0` 1 next page, 2 peek start, 3 peek end */
    DK_FOCUS_CELLS_CONSUMED = 24,
} dk_focus_action;

/** A dialog step in the word of `DK_FOCUS_DIALOG_STEPS`: kind 1 close, 2 confirmed (value 0 or 1), 3 chosen (value the entry). */
#define DK_DIALOG_STEP(kind, value) ((int32_t)(((kind) << 16) | ((value) & 0xffff)))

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

/** One chord a component acts on, as the Rust `Chord`: a key (`kind` DK_INPUT_KEY, `control` a `dk_key`) or a turn (`kind` DK_INPUT_ENCODER, `control` the encoder 0 to 7), and the
    flag bits that must be set and clear. With `group` 1 `control` names a key group (the page keys 0 to 5 are the device's `page` key group; a group of TRIG keys, encoder clicks or
    data encoders) and not one key. The flag bits are the Rust `EventFlags` (down 1, func 2, double 4, repeat 8, tap 16, hold 32, long hold 64): a release is a chord with `clear` = down.
    The lists pushed with `dk_ui_view_set_chords` are arrays of these. */
typedef struct dk_chord {
    uint32_t kind;  /**< a `dk_input_kind` */
    dk_key control; /**< a `dk_key` for a key (or the group's first key); the encoder for a turn */
    uint32_t group; /**< 0 the exact key, 1 the key group of `control` */
    uint32_t set;   /**< flag bits that must be set */
    uint32_t clear; /**< flag bits that must be clear */
} dk_chord;

/** Make `focus` an empty focus for `view`: writes the size and version, zeroes the rest, keeps `view` and pushes the empty chord list. Safe to repeat. Faults on a null pointer. */
void dk_focus_init(dk_focus *focus, dk_ui_view *view);

/** Declare a list of `count` rows, `visible` on screen, item sensitivity `sens`. The first component added has the focus. Faults when the focus is full. Returns its id. */
dk_component dk_focus_add_list(dk_focus *focus, uint32_t count, uint32_t visible, int32_t sens);
/** Declare a confirm window (`trig_passes`: TRIG keys go on). Faults when full. */
dk_component dk_focus_add_confirm(dk_focus *focus, uint32_t trig_passes);
/** Declare a choice of `count` entries, navigated vertically when `vertical`. Faults when full. */
dk_component dk_focus_add_choice(dk_focus *focus, uint32_t count, uint32_t vertical);
/** Declare a text field holding `initial` (`len` bytes, at most `DK_FOCUS_TEXT`); `allow_empty` lets YES finish with no text. Faults when full. */
dk_component dk_focus_add_text(dk_focus *focus, const uint8_t *initial, uint32_t len,
                               uint32_t allow_empty);
/** Declare a side panel pair (`has_left`, `has_right`). Faults when full. */
dk_component dk_focus_add_panel(dk_focus *focus, uint32_t has_left, uint32_t has_right);
/** Declare a track toggle of `pages` pages (at least 1). Faults when full. */
dk_component dk_focus_add_toggle(dk_focus *focus, uint32_t pages);
/** Declare a parameter page of cells (the cells come with each `dk_focus_route` too). The ranges of the `cells` there are now are checked here: a cell whose range (`max - min`, above 0) is smaller
    than one step of its feel's unit faults now, with its index in the log (the Rust `FocusError::BadCell`), and not at the first turn of its knob. With `own_page_key` below `DK_FOCUS_PAGE_KEYS` the page
    also handles its parameter page key (tap cycles, hold peeks); `DK_FOCUS_NO_PAGE_KEY` leaves the parameter page keys to the view pool, which closes the page and passes them on. Faults when
    full, when a cell is bad, when `cells` is NULL or when `own_page_key` is above `DK_FOCUS_NO_PAGE_KEY`; the focus is then as it was. */
dk_component dk_focus_add_cells(dk_focus *focus, uint32_t own_page_key, const dk_cells *cells);

/** Give `component` the focus (pushes its chords). Faults when it is not one of the focus's. */
void dk_focus_set(dk_focus *focus, dk_component component);
/** The focus to the next component, wrapping; returns the new holder. Faults when the focus is empty. */
dk_component dk_focus_next(dk_focus *focus);
/** The focus to the previous component, wrapping; returns the new holder. Faults when the focus is empty. */
dk_component dk_focus_previous(dk_focus *focus);
/** The component with the focus, or `DK_FOCUS_NONE` when the focus is empty. */
dk_component dk_focus_focused(const dk_focus *focus);
/** Step 1 of the routing order: offer `event` to the focused component. `cells` is read only by a cells component (NULL otherwise; a NULL with a focused cells component faults);
    `seed` feeds a text field's random name (the block clock is fine). The glue reads the block clock `dk_time_blocks()` (<dk/core/time.h>) itself: the knob motions settle from the difference of two readings (the Rust behaviours take `now`), so a module passes no time and calls no tick. Fills `out` on every call; `out->handled` is 0 when the module's own handler is next. */
void dk_focus_route(dk_focus *focus, const dk_input_event *event, const dk_cells *cells,
                    uint32_t seed, dk_route *out);

/** The page of a track toggle component and its pages, for the page dots of the track grid (<dk/ui/components/track_grid.h> `paging`): the one owner of the paging is the toggle, so the
    grid reads this and the module copies no page or count. Faults when `component` is not a toggle. */
void dk_focus_toggle_paging(const dk_focus *focus, dk_component component, dk_paging *out);
/** The cell the cells component shows its value for instead of its label, or -1 for none, for the `count` cells there are now (-1 when its cell is gone, or when the turning of it ended: the glue reads the block clock itself). */
int32_t dk_focus_peeked_cell(const dk_focus *focus, dk_component component, uint32_t count);
/** The page of cells a cells component shows (0 for the first), for the `count` cells there are now (pulled back when the cells shrank, even with no event since). */
uint32_t dk_focus_cells_page(const dk_focus *focus, dk_component component, uint32_t count);

#endif
