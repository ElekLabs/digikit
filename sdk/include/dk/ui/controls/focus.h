/* <dk/ui/controls/focus.h>: DRAFT FOR REVIEW, not built and not declared in sdk/decl yet. The runtime provider follows once the glue of #1220 lands.

   The focus chain of one view (docs/design/design-system.md, "Focus"): the module declares the focusable components of its view and which one has the focus, and
   routes every input event of the view through `dk_focus_route`. The behaviours (list cursor, dialog, text field, side panel, track toggle, parameter cells) are the
   dkcontrols crate; this file is the thin glue to it. Order of handling: the focused component's behaviour, then the module's own handler, then the view pool's defaults.

   Every function here is a package-side import (design-system.md section 16, "Where component code lives"): the behaviour and, for the parameter page, its draw live once in the
   system package; this header holds only the declaration, the types and the docs, so modules gain a runtime version floor and flashed code must not include it.

   Glue template (the #1220 review, with the agreed changes):
   - The caller owns a fixed-size state, `dk_focus`. `dk_focus_init` writes its `size` and `version` (u16 each) and zeroes the rest; every other call checks both and
     faults loudly on a mismatch, a null pointer or a bad argument (no silent no-op, no stale output). A failing verb leaves the state as it was.
   - Verbs are `dk_focus_<verb>(&state, ...)`. Inputs are arguments, never flags in the state. Events are `const dk_input_event *` (<dk/platform/input_event.h>).
   - Chords are not part of the state glue: `dk_focus_chord` reads them out for the scope seam.

   Rust to C (the provider maps, with a host test over fakes planned before it is built): a Rust `Option` becomes a sentinel (`DK_FOCUS_NONE`, -1 for a missing cell or
   index, 0 for no argument), a `Result` error becomes the loud fault of the verb (the state untouched), and each `*Action` enum of the dkcontrols crate becomes one
   `dk_focus_action` code with its payload in `arg0` and `arg1`. `Unhandled` is `handled == 0`, not a code. */
#ifndef DK_UI_CONTROLS_FOCUS_H
#define DK_UI_CONTROLS_FOCUS_H
#include <dk/gen/keys.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/input_event.h>
#include <stdint.h>

/** Limits of the focus chain, fixed by the Rust owner. */
enum {
    DK_FOCUS_VERSION = 1,  /**< the version of `dk_focus` this header describes */
    DK_FOCUS_CAPACITY = 8, /**< the most components of one focus */
    DK_FOCUS_TEXT = 24,    /**< the most bytes of a text component */
    /** The 32-bit words of the state: the size of the Rust `Focus` on a 32-bit target (`FOCUS_WORDS` in packages/dkcontrols/src/focus.rs, 1448 bytes). Both sides assert it:
        a change of `Focus` stops the 32-bit build there, and the `_Static_assert` below stops this header. */
    DK_FOCUS_WORDS = 362,
    DK_FOCUS_PAGE_KEYS = 6, /**< the parameter page keys (the Rust `PAGE_KEYS`) */
    DK_FOCUS_NO_PAGE_KEY =
        DK_FOCUS_PAGE_KEYS, /**< `own_page_key` of `dk_focus_add_cells` for a page that handles no page key */
};

/** The value `dk_focus_focused` returns for an empty focus. */
enum { DK_FOCUS_NONE = -1 };

/** The state of one view's focus chain. Caller-owned, opaque: initialise with `dk_focus_init`, then only through the verbs. */
typedef struct dk_focus {
    uint16_t size;                  /**< bytes of this struct, written by `dk_focus_init` */
    uint16_t version;               /**< `DK_FOCUS_VERSION`, written by `dk_focus_init` */
    uint32_t words[DK_FOCUS_WORDS]; /**< private */
} dk_focus;
_Static_assert(sizeof(dk_focus) == 4 + 4 * DK_FOCUS_WORDS,
               "dk_focus: the words follow the Rust Focus size");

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

/** The feel of a cell's encoder, beside the stock `DK_ROW_*` roles (<dk/gen/page_consts.h>): two digikit defaults that have no stock role yet (design-system.md section 16, item 3). */
enum {
    DK_FEEL_DETENT =
        0x100, /**< a small number: one step per detent, four pushed (`TurnCurve::detent`) */
    DK_FEEL_CHOICE =
        0x101, /**< a choice: one step per three detents, pushed or not (`TurnCurve::choice(3)`) */
};

/** One cell of a parameter page as the module shows it now. The module owns `value`; the behaviour only proposes a new one. It matches the Rust `Cell`, with the feel as a role:
    C passes a `feel`, and the provider maps it to the `TurnCurve` through the one feel model (the table the rows use), so the curves are never written in C. */
typedef struct dk_cell {
    uint32_t
        is_choice; /**< 0 a number from `min` to `max`, 1 a choice of `max + 1` labels (2 to 16; `min` is 0) */
    int32_t min;   /**< the lowest value of a number */
    int32_t max;   /**< the highest value of a number, or the last choice */
    int32_t value; /**< the value now */
    uint32_t
        feel; /**< a `DK_ROW_*` role or `DK_FEEL_DETENT` / `DK_FEEL_CHOICE`; any other value faults */
} dk_cell;

/** The cells of a parameter page, read on every event: nothing of them is copied, so the count and the kinds may change while the page is open. */
typedef struct dk_cells {
    void *arg;                                             /**< passed to both calls */
    uint32_t (*count)(void *arg);                          /**< how many cells there are now */
    void (*cell)(void *arg, uint32_t index, dk_cell *out); /**< fills cell `index`, below `count` */
} dk_cells;

/** What a component reported, one code per variant of the Rust action enums of the dkcontrols crate (`Unhandled` is `dk_route.handled == 0`). Payload in `arg0` and `arg1`. */
typedef enum dk_focus_action {
    DK_ACTION_NONE = 0,
    DK_ACTION_LIST_MOVED = 1,  /**< list: the cursor moved */
    DK_ACTION_LIST_PICKED = 2, /**< list: `arg0` the row */
    DK_ACTION_LIST_BACK = 3,
    DK_ACTION_LIST_ADJUSTED = 4, /**< list: `arg0` the signed amount */
    DK_ACTION_LIST_CONSUMED = 5,
    DK_ACTION_DIALOG_MOVED = 6, /**< dialog: `arg0` the entry */
    DK_ACTION_DIALOG_STEPS =
        7, /**< dialog: `arg0` and `arg1` are steps (`DK_DIALOG_STEP(kind, value)`; 0 for none) */
    DK_ACTION_DIALOG_SWALLOWED = 8,
    DK_ACTION_TEXT_EDITED = 9,
    DK_ACTION_TEXT_FINISHED = 10, /**< text: `arg0` 1 when the call is done */
    DK_ACTION_TEXT_CANCELLED = 11,
    DK_ACTION_TEXT_OPEN_PICKER = 12,
    DK_ACTION_TEXT_IGNORED = 13,
    DK_ACTION_PANEL_OPEN = 14, /**< panel: `arg0` 0 left, 1 right */
    DK_ACTION_PANEL_BACK_TO_MAIN = 15,
    DK_ACTION_PANEL_CLOSE = 16,
    DK_ACTION_PANEL_IGNORED = 17,
    DK_ACTION_TOGGLE_TOGGLE = 18, /**< toggle: `arg0` the track */
    DK_ACTION_TOGGLE_PAGE_CHANGED = 19,
    DK_ACTION_TOGGLE_CONSUMED = 20,
    DK_ACTION_CELLS_CHANGED =
        21, /**< cells: `arg0` the cell, `arg1` its new value (the module writes it, and may refuse) */
    DK_ACTION_CELLS_PAGE_CHANGED = 22,
    DK_ACTION_CELLS_PAGE_KEY = 23, /**< cells: `arg0` 1 next page, 2 peek start, 3 peek end */
    DK_ACTION_CELLS_CONSUMED = 24,
} dk_focus_action;

/** A dialog step in the word of `DK_ACTION_DIALOG_STEPS`: kind 1 close, 2 confirmed (value 0 or 1), 3 chosen (value the entry). */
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

/** One chord a component acts on, as the Rust `Chord`: a key (`kind` DK_INPUT_KEY, `control` a `dk_key`; the page keys 0 to 5 are the device's `page` key group) or a turn
    (`kind` DK_INPUT_ENCODER, `control` the encoder 0 to 7), and the flag bits that must be set and clear. The flag bits are the Rust `EventFlags` (down 1, func 2, double 4, repeat 8, tap 16, hold 32,
    long hold 64): a release is a chord with `clear` = down. */
typedef struct dk_chord {
    uint32_t kind;  /**< a `dk_input_kind` */
    dk_key control; /**< a `dk_key` for a key; the encoder for a turn */
    uint32_t set;   /**< flag bits that must be set */
    uint32_t clear; /**< flag bits that must be clear */
} dk_chord;

/** Make `focus` an empty focus: writes the size and version, zeroes the rest. Safe to repeat. Faults on a null pointer. */
void dk_focus_init(dk_focus *focus);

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
/** Declare a parameter page of cells (the cells come with each `dk_focus_route`). With `own_page_key` below `DK_FOCUS_PAGE_KEYS` the page also handles its parameter page key (tap cycles, hold peeks);
    `DK_FOCUS_NO_PAGE_KEY` leaves the parameter page keys to the view pool, which closes the page and passes them on. Faults when full or when `own_page_key` is above `DK_FOCUS_NO_PAGE_KEY`. */
dk_component dk_focus_add_cells(dk_focus *focus, uint32_t own_page_key);

/** Give `component` the focus. Faults when it is not one of the focus's. */
void dk_focus_set(dk_focus *focus, dk_component component);
/** The focus to the next component, wrapping; returns the new holder. Faults when the focus is empty. */
dk_component dk_focus_next(dk_focus *focus);
/** The focus to the previous component, wrapping; returns the new holder. Faults when the focus is empty. */
dk_component dk_focus_previous(dk_focus *focus);
/** The component with the focus, or `DK_FOCUS_NONE` when the focus is empty. */
dk_component dk_focus_focused(const dk_focus *focus);
/** Step 1 of the routing order: offer `event` to the focused component. `cells` is read only by a cells component (NULL otherwise; a NULL with a focused cells component faults);
    `seed` feeds a text field's random name (the block clock is fine). Fills `out` on every call; `out->handled` is 0 when the module's own handler is next. */
void dk_focus_route(dk_focus *focus, const dk_input_event *event, const dk_cells *cells,
                    uint32_t seed, dk_route *out);

/** Time passed (`elapsed_ms`, the difference of two clock readings): ends the value peek of a cells component once its turning has ended. */
void dk_focus_tick(dk_focus *focus, uint32_t elapsed_ms);

/** The cell the cells component shows its value for instead of its label, or -1 for none. */
int32_t dk_focus_peeked_cell(const dk_focus *focus, dk_component component);
/** The page of cells a cells component shows (0 for the first). */
uint32_t dk_focus_cells_page(const dk_focus *focus, dk_component component);

/** The number of chords of the focused component (0 for an empty focus). The scope seam reads them to leave those chords to the component. */
uint32_t dk_focus_chord_count(const dk_focus *focus);
/** Chord `index` (below `dk_focus_chord_count`) of the focused component into `out`. */
void dk_focus_chord(const dk_focus *focus, uint32_t index, dk_chord *out);

#endif
