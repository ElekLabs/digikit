/* <dk/ui/controls/focus.h>: the focus chain of one view (docs/design/design-system.md, "Focus"). The module declares the focusable components of its view and routes every input event of the view through
   `dk_focus_route`; the behaviour is the dkcontrols crate (`Focus`, `CellPage`), linked once into the system package and called through the imports declared below (sdk/decl/imports/runtime.toml, `kind = "helper"`),
   so a module that calls one carries the runtime version that serves it (`since` of its import: an older runtime refuses the module at load). This header holds the state, the types and the docs.
   Hand-written; no allocation. Flashed code never includes it.

   Built now: the parameter page component (`dk_focus_add_cells`), the first user (tests/fixtures/modules/focus-page; mantra's knob page adopts it later). The other components of the dkcontrols crate (list cursor,
   dialog, text field, side panel, track toggle) join the same state and `dk_focus_route` with their own `dk_focus_add_*` import and their own kind and action codes, appended to the ones below.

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
   - The chord push to the view pool is not built: the pool decides by its own table until the shortcuts session adds `dk_ui_view_set_chords` with the page scopes (design-system.md section 16, "The seam to
     core/ui"). `dk_focus_init` keeps the view for it; nothing reads it yet, and a focus pushes its chords nowhere. What a component does not take goes on to the module's handler and the pool's defaults as before. */
#ifndef DK_UI_CONTROLS_FOCUS_H
#define DK_UI_CONTROLS_FOCUS_H
#include <dk/shared/keys.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>
#include <dk/ui/gen/focus_words.h>
#include <stdint.h>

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
    uint16_t version;               /**< `DK_FOCUS_VERSION`, written by `dk_focus_init` */
    dk_ui_view *view;               /**< private: the view `dk_focus_init` was given */
    uint32_t words[DK_FOCUS_WORDS]; /**< private: the Rust `Focus` */
} dk_focus;

/** One component of a focus, by the order it was added (0 for the first). */
typedef int32_t dk_component;

/** The kind of a component, and so of the action it reports. */
typedef enum dk_component_kind {
    DK_COMPONENT_CELLS = 1,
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

/** One chord a component acts on, as the Rust `Chord`: a key (`kind` DK_INPUT_KEY, `control` a `dk_key`) or a turn (`kind` DK_INPUT_ENCODER, `control` the encoder 0 to 7), and the
    flag bits that must be set and clear. With `group` 1 `control` names a key group (the page keys 0 to 5 are the device's `page` key group; a group of TRIG keys, encoder clicks or
    data encoders) and not one key. The flag bits are the Rust `EventFlags` (down 1, func 2, double 4, repeat 8, tap 16, hold 32, long hold 64): a release is a chord with `clear` = down.
    The lists pushed with `dk_ui_view_set_chords` are arrays of these. Declared here until the shortcuts session moves it to core/ui's header with the push (part D); nothing builds or reads it yet. */
typedef struct dk_chord {
    uint32_t kind;  /**< a `dk_input_kind` */
    dk_key control; /**< a `dk_key` for a key (or the group's first key); the encoder for a turn */
    uint32_t group; /**< 0 the exact key, 1 the key group of `control` */
    uint32_t set;   /**< flag bits that must be set */
    uint32_t clear; /**< flag bits that must be clear */
} dk_chord;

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

/** Step 1 of the routing order: offer `event` to the focused component. `cells` is read only by a cells component (NULL otherwise; a NULL with a focused cells component is refused). A cell that cannot be read,
    or whose range cannot fit its feel, is refused: the event is not handled and nothing changes. Encoders A to D turn cells 0 to 3 of the page shown, LEFT and RIGHT move the pages, PAGE, YES and NO are not
    handled (the module's, then the pool's). Fills `out` on every call; `out->handled` is 0 when the module's own handler is next. */
void dk_focus_route(dk_focus *focus, const dk_input_event *event, const dk_cells *cells,
                    dk_route *out);

/** The cell the cells component `component` shows its value for instead of its label (the cell turned last, until its knob has been still for 4 s of the block clock), or `DK_FOCUS_NONE`, for the `count` cells there are
    now (none when its cell is gone). Call it in `draw`: it reads the clock, so the end of a peek shows with no event. */
int32_t dk_focus_peeked_cell(dk_focus *focus, dk_component component, uint32_t count);

/** The page of cells a cells component shows (0 for the first), for the `count` cells there are now (pulled back when the cells shrank, even with no event since). Call it in `draw`. */
uint32_t dk_focus_cells_page(dk_focus *focus, dk_component component, uint32_t count);

#endif
