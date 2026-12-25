/* script.h: key-script stories. A script is a list of steps, each a `dk_input_event` the component's behaviour gets or a move of the block clock; the player (packages/dkstories/src/script)
   routes every event through the real behaviours (a parameter page of cells, a track toggle and a scroll view through the dkcontrols `Focus`; the browser, with its side panels and INFO page, through the device's own `Browser` of dkrt-menu-list, which holds a `Focus` of its own),
   with the story's own block clock under them, and hands back what the component shows after the steps played. The story's draw then draws it with the real component (the same C the device
   runs), so a frame is a pure function of the script. Writing one: packages/dkstories/README.md "Key-script stories".
   - Steps: a key is `{DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_LEFT, DK_INPUT_FLAG_DOWN, 0, 0}, 0}`, its release `{..., DK_INPUT_FLAG_TAP, ...}` (the bits the firmware puts in its key event); a turn is
     `{DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, +3, 0}, 0}` (encoder A, 3 counts; `DK_INPUT_ENCODER_LEVEL` is the list's encoder; `coarse` 1 while pushed in); time is `{DK_STEP_ADVANCE, {0}, 4500}` (blocks of
     the block clock, 1500 a second: `DK_BLOCKS_PER_SECOND`), which components read as `dk_time_blocks`.
   - Frames: each frame function plays the first n steps with `dk_story_script_play` and draws the state. `observe` is how a component that keeps state between draws follows the script (a scrolling name
     advances at each step, as the device does at each redraw). */
#ifndef DK_STORY_SCRIPT_H
#define DK_STORY_SCRIPT_H
#include <dk/core/time.h>
#include <dk/platform/input_event.h>
#include <dk/shared/keys.h>
#include <dk/ui/controls/focus.h>
#include <stdint.h>

enum {
    DK_STORY_CELLS_MAX = 16,             /**< the most cells of a script's parameter page */
    DK_STORY_PRESS = DK_INPUT_FLAG_DOWN, /**< the flags of a key's press */
    DK_STORY_RELEASE = DK_INPUT_FLAG_TAP /**< the flags of the release that ends a tap */
};

/** What a step does. */
typedef enum dk_story_step_kind {
    DK_STEP_EVENT = 1,   /**< `event` goes to the focused component at the clock's reading */
    DK_STEP_ADVANCE = 2, /**< the block clock moves on by `blocks` */
    DK_STEP_CAPTURE =
        3, /**< SHORTCUTS: the user completes chord number `blocks` of the script's `chords`; a page that waits for a chord takes it, one that does not never sees it */
    DK_STEP_ANSWER =
        4, /**< SHORTCUTS: the user answers the stock confirm the page asked: YES when `blocks` is 1, NO when 0, and 2 when the confirm cannot open (the firmware's dialog, not a key of the page) */
    DK_STEP_REFUSE =
        5 /**< SHORTCUTS: from here on the source saves no change, for reason `blocks` (dk_story_refusal) */
} dk_story_step_kind;

/** Why the SHORTCUTS source of a script saves no change. */
typedef enum dk_story_refusal {
    DK_REFUSE_NO_PROJECT = 0,
    DK_REFUSE_NO_ROOM = 1,
    DK_REFUSE_MODULE_GONE = 2,
    DK_REFUSE_NEWER = 3,
    DK_REFUSE_SHORTCUTS_FULL = 4,
    DK_REFUSE_STORE = 5,
    DK_REFUSE_NOT_HERE = 6
} dk_story_refusal;

/** A chord of keys: a hold key and a press key, or a run of `count` consecutive press keys (`DK_KEY_TRIG1` and 16: the 16 TRIG keys). */
typedef struct dk_story_chord {
    uint32_t hold;  /**< a logical key of <dk/shared/keys.h>, 0 for none */
    uint32_t press; /**< a logical key */
    uint32_t count; /**< the keys of the press: 0 or 1 for one key */
} dk_story_chord;

/** One step of a script. */
typedef struct dk_story_step {
    uint32_t kind;        /**< a `dk_story_step_kind` */
    dk_input_event event; /**< DK_STEP_EVENT: the event; the firmware's flag bits for a key */
    uint32_t
        blocks; /**< DK_STEP_ADVANCE: blocks of the block clock; DK_STEP_CAPTURE: the index of the chord in the script's `chords`; DK_STEP_ANSWER: 1 YES, 0 NO, 2 it could not open */
} dk_story_step;

/** The behaviour a script drives. */
typedef enum dk_story_component {
    DK_SCRIPT_LIST =
        1, /**< the device's MODULES browser (`entries`): its rows on screen, sensitivity, stock list feel and sort, and its side panels (LEFT and RIGHT open them) */
    DK_SCRIPT_CELLS =
        2, /**< a parameter page over `cells` (`own_page_key`: 0 to 5, or DK_FOCUS_NO_PAGE_KEY) */
    DK_SCRIPT_TOGGLE =
        4, /**< a track toggle screen of `pages` pages (`on_mask`): TRIG keys switch cells, UP and DOWN change the page */
    DK_SCRIPT_SCROLL =
        5, /**< a scroll view (`scroll_rows` rows, `scroll_fit` on screen): UP and DOWN move the page, FUNC a screen, the level encoder by the list's feel, NO is taken */
    DK_SCRIPT_SHORTCUTS =
        6, /**< the device's SHORTCUTS page over a sample source (dkrt-menu-list `ShortcutsPage`): read it after the play with `dk_story_shortcuts_page` */
    DK_SCRIPT_SHORTCUTS_READ_ONLY =
        7 /**< as DK_SCRIPT_SHORTCUTS, over a source that cannot keep a change: the page offers no recording */
} dk_story_component;

/** One module of a LIST script (the browser's `id` and the label it shows). */
typedef struct dk_story_entry {
    const char *id;
    const char *name;
} dk_story_entry;

/** A script: the component it drives and the steps. Static data in the story file. */
typedef struct dk_story_script {
    uint32_t component;            /**< a `dk_story_component` */
    const dk_story_entry *entries; /**< LIST: the modules the browser lists */
    uint32_t entry_count;          /**< LIST */
    uint32_t own_page_key;         /**< CELLS */
    const dk_cell *
        cells; /**< CELLS: the cells and their values at the start (DK_FEEL_DETENT, DK_FEEL_CHOICE or DK_FEEL_SWITCH) */
    uint32_t cell_count; /**< CELLS */
    uint32_t pages; /**< TOGGLE: the pages of the screen (a page holds the cells of one grid) */
    uint32_t
        on_mask; /**< TOGGLE: the cells that are on at the start, bit n the cell n counted over all pages (the first 32) */
    uint32_t scroll_rows; /**< SCROLL: the rows of the content */
    uint32_t scroll_fit;  /**< SCROLL: the rows the screen holds */
    const dk_story_step *steps;
    uint32_t step_count;
    const dk_story_chord
        *chords;          /**< SHORTCUTS: the chords the script's DK_STEP_CAPTURE steps complete */
    uint32_t chord_count; /**< SHORTCUTS */
} dk_story_script;

/** What the component shows after the steps played. */
typedef struct dk_story_state {
    uint32_t now;      /**< the block clock reading the script reached */
    uint32_t handled;  /**< 1 when the component took the last event */
    uint32_t selected; /**< LIST: the cursor row */
    uint32_t page;     /**< CELLS and TOGGLE: the page shown, 0 for the first */
    int32_t peeked;    /**< CELLS: the cell that shows its value in place of its label, or -1 */
    int32_t
        changed; /**< CELLS: the cell whose value the page changed last (a module's selection), or -1; TOGGLE: the cell switched last, counted over all pages, or -1 */
    uint32_t
        page_taps; /**< CELLS: the taps of the page's own parameter page key (a module cycles its pages by them) */
    uint32_t key_peek; /**< CELLS: 1 while the page key's peek of all values is on */
    int32_t panel;     /**< LIST: the open side panel, 0 left, 1 right, or -1 for none */
    uint32_t top;      /**< SCROLL: the first row on screen */
    int32_t value
        [DK_STORY_CELLS_MAX]; /**< TOGGLE: 1 for each cell of the shown page that is on; CELLS: the value of each cell; LIST: the entry on each row (the browser sorts), -1 past the last */
} dk_story_state;

/** Follows a script: called with the state before the first step and after each step, the block clock at the moment reached. */
typedef void (*dk_story_observe)(void *arg, const dk_story_state *state);

/** Plays the first `steps` steps of `script` from the start and leaves the last state in `out`. The block clock stays at the moment reached, for the draw that follows (the runner puts it back
    to 0 before each story). `observe` may be NULL. Fails loudly (the runner stops) on a script the behaviours refuse. */
void dk_story_script_play(const dk_story_script *script, uint32_t steps, dk_story_observe observe,
                          void *arg, dk_story_state *out);

/** The page of the last SHORTCUTS script played (the `dksp_page` of runtime/apps/digikit-menu/src/dksp_page.h), valid until the next script is played; NULL when the last script was another component. */
const void *dk_story_shortcuts_page(void);

/** The decimal text of `value` in `out` (a value text for a cell: 12 bytes hold any int32). */
static inline void dk_story_number_text(char out[12], int32_t value)
{
    char digits[12];
    uint32_t n = 0, at = 0, magnitude = value < 0 ? 0u - (uint32_t)value : (uint32_t)value;
    do {
        digits[n++] = (char)('0' + magnitude % 10u);
        magnitude /= 10u;
    } while (magnitude);
    if (value < 0)
        out[at++] = '-';
    while (n)
        out[at++] = digits[--n];
    out[at] = 0;
}

#endif
