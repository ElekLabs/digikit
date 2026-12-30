/**
 * @file dk/platform/ui.h
 *
 * These functions show menus, lists, dialogs and your own screens on the device.
 *
 * Use them to give your module a user interface. Call `dk_ui_open` in `init` to get the `dk_ui` handle. It returns DK_E_MISSING when the image has no core/ui, and your module can then run without screens.
 * This header has the menu and screen structs, and the calls that need them.
 *
 * Menus: describe a menu with a `dk_ui_menu_desc`, make it one time with `dk_ui_menu_new`, and open it with `dk_ui_menu_open`. Its `fill` function adds the rows each time the menu opens or is refreshed:
 *
 *   static void fill(dk_ui_menu *m, void *arg) {
 *       dk_ui_menu_add_action(m, "APPLY", apply, arg, 0);
 *       dk_ui_menu_add_toggle(m, "LOUD", &loud, loud_changed, arg);
 *   }
 *   static const dk_ui_menu_desc main_desc = {.name = "MyMenu", .title = "MY MODULE", .fill = fill};
 *   dk_ui_menu_open(dk_ui_menu_new(ui, &main_desc));
 *
 * For the settings of your module, set the `menu` member of `dk_module`. The DIGIKIT menu then shows SETTINGS... and calls your function when the user opens it:
 *
 *   static void menu(dk_module_ctx *ctx, dk_ui_menu *m) { dk_ui_menu_add_action(m, "RESET", reset, 0, 0); }
 *
 * Keys in a menu: YES runs the action of a row, changes a toggle or sets the check mark of a list row. The encoder changes a value row.
 * In a list, RIGHT opens the side panel. A choice in the panel closes it and runs the row. LEFT or NO closes the panel. NO in a menu goes back.
 *
 * Memory:
 * - A text is copied when you add a row or open a dialog. You can use your buffer again.
 * - Callbacks, their `arg` and descriptions must stay in the static memory of your module, never on the stack.
 * - Callbacks run in the UI task. The callback of a dialog runs after the dialog closes.
 * - When your module is unloaded, its menus, screens and windows are closed, and no call reaches your code after that. */
#ifndef DK_PLATFORM_UI_H
#define DK_PLATFORM_UI_H
/* For maintainers: core/ui implements the calls for each device with the firmware's own views. The generated prototypes are in <dk/shared/imports.h>.
   A menu's descriptor, row callbacks, value pointers and submenu rows are dropped at unload; its firmware view stays in the heap (freed in a later stage). A module whose settings page is open in the DIGIKIT menu
   is not unloaded or reloaded meanwhile (DK_E_RELOAD_MENUS until the page is left). The view and window pools are shared; popup and progress windows are released by close, then the firmware's sweep
   (finding 188 section 5); nothing is pushed, popped or closed from a destructor or a detach callback. On the Syntakt, NO closing a popup is open until a device test shows it.
   The input event layout and the flag bits are findings 201 and 202. Chords: docs/plans/shortcuts.md 8.6a, 8.8c. */
#include <stdint.h>
#include <dk/shared/imports.h>
#include <dk/platform/canvas.h>
#include <dk/platform/input_event.h>
#include <dk/shared/keys.h>

/** The size of a row text and of a list text, the NUL included. A selected plain text row of a list scrolls. */
#define DK_UI_ROW 24
#define DK_UI_LIST_TEXT 80
/** The number of characters that a toast shows. */
#define DK_UI_TOAST 32

/** Adds the rows of a menu, or of the side panel of a list.
    @param m the menu or panel to fill
    @param arg the `arg` of the menu */
typedef void dk_ui_fill_fn(dk_ui_menu *m, void *arg);

/** The flags of a menu. */
enum {
    DK_UI_TEXT_PAGE = 1, /**< the rows are text to read: no row is marked, and the keys scroll */
    DK_UI_LIST =
        2, /**< a list with small rows, a title bar, a column of check marks and a side panel */
    DK_UI_WIDE =
        4, /**< a menu with a title bar and rows of the full width, without check marks or side panel */
};

/** The description of a menu or list on the firmware's own screens. The menu keeps the pointer to it. */
typedef struct dk_ui_menu_desc {
    const char *name;    /**< the name of the screen, for logs */
    const char *title;   /**< the title */
    uint32_t flags;      /**< DK_UI_* flags */
    dk_ui_fill_fn *fill; /**< adds the rows */
    void *arg;           /**< given to `fill`, `panel`, `check` and `back` */
    /** The next members are for DK_UI_LIST. DK_UI_WIDE also uses `empty` and `back`. Each can be 0. */
    const char *empty; /**< the text of a list without rows */
    void (*panel)(
        dk_ui_menu *panel, int32_t row,
        void *
            arg); /**< RIGHT on a row: add the rows of the side panel. `row` counts from 0, in the order added */
    void (*check)(void *arg, int32_t row, int32_t on); /**< YES changed the check mark of a row */
    int32_t (*back)(void *arg); /**< NO on the list: return 1 to keep the list open */
} dk_ui_menu_desc;

/** Makes a menu. Make each menu one time, in `init` or `menu`, not each time you show it. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the menu; it is not copied, so it must stay valid
    @return the menu, or NULL when `ui` is not valid, `desc` is NULL, memory is full or the 48 menus of loadable modules are in use
    @since 0.7.0 */
dk_ui_menu *dk_ui_menu_new(dk_ui *ui, const dk_ui_menu_desc *desc);

/** Shows a dialog with a list of items. NO closes it and does not call `done`. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param title the title, cut to 23 characters
    @param items `n` texts, each cut to 79 characters. In "NAME\tREST", the REST parts start at the same column in all items
    @param n the number of items, 1 to 32. The firmware's choice window keeps the y position of every row in an array of 8 words, the title included: above 7 items a longer choice writes past the window's heap block (black box, crash). For more, use a DK_UI_LIST or DK_UI_WIDE menu (<dk/page/preset_list.h> is one for presets).
    @param done called as `done(arg, index)` with the selected item
    @param arg given to `done`
    @return 0 when shown; DK_E_BUSY when another dialog is open; DK_E_NOMEM when memory is full; -1 when `items` is NULL or `n` is out of range. On an error, `done` is not called
    @since 0.7.0 */
int32_t dk_ui_choice(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                     dk_ui_choice_fn *done, void *arg);

/** As `dk_ui_choice`, but with item `start` selected when the dialog opens.
    @param ui the handle from `dk_ui_open`
    @param title the title, cut to 23 characters
    @param items `n` texts
    @param n the number of items, 1 to 32
    @param start the index of the selected item; an index that is not 0 to n-1 selects item 0
    @param done called as `done(arg, index)` with the selected item
    @param arg given to `done`
    @return as `dk_ui_choice`
    @since 0.13.3 */
int32_t dk_ui_choice_at(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                        int32_t start, dk_ui_choice_fn *done, void *arg);

/* The other calls are in <dk/ui/gen/imports.h>: dialogs, messages, menu rows and `dk_ui_tick`, a timer in the UI task. A list starts on a row with `dk_ui_menu_select` before `dk_ui_menu_open`. */

/* Module screens: `dk_ui_view_open` opens a screen that your module draws, from a `dk_ui_view_desc`. */

/**
 * The description of a screen that your module draws. `dk_ui_view_open` copies it. Its callbacks run in the UI task and must be short.
 *
 * A full-screen view covers the screen and gets the keys first. A view with the flag DK_UI_VIEW_OVERLAY is drawn over the firmware screen, gets no events and passes each key on.
 *
 * A key that the full-screen view does not use (`input` returned 0 for the press, or there is no `input`) does one of these:
 * - NO closes the view. The screen below does not get it. FUNC + NO does the same.
 * - The page keys (TRIG, SRC, FLTR, AMP, FX, MOD) and SETTINGS close the view and go to the screen below.
 * - TRIG1 to TRIG16, the arrows, YES, the encoder pushes and LEVEL_PUSH stop: the screen below does not get them.
 * - All other keys, such as PLAY, STOP, TRK and FUNC, go to the screen below.
 *
 * A view gets the repeats and the release of a key when it took the press. When it closes while such a key is down, `input` first gets a release of that key with `flags` 0.
 */
typedef struct dk_ui_view_desc {
    uint32_t size; /**< `sizeof (dk_ui_view_desc)`; another size is refused */
    const char *
        id; /**< the name of the view in your module, required. Opening an `id` that is open gives that view again. Keep it in static memory */
    uint32_t flags; /**< DK_UI_VIEW_* flags */
    void (*draw)(
        void *arg,
        const dk_canvas *
            canvas); /**< required; draws each frame. A full-screen canvas is cleared first, an overlay canvas is not */
    int32_t (*input)(
        void *arg,
        const dk_input_event *
            event); /**< NULL, or gets the keys and turns of a full-screen view. Return 1 when you used a key, 0 to pass it on. A turn is always used */
    void (*closed)(
        void *
            arg); /**< NULL, or runs one time after the view leaves the screen. It does not run when the module is unloaded */
    void *arg;    /**< given to each callback; keep it in static memory */
    void (*tick)(void *arg); /**< NULL, or the timer of the view: it runs while the view is open */
    uint32_t
        tick_ms; /**< the period of `tick` in milliseconds, above 0 when `tick` is set; a period over 1,000,000 is cut to it */
} dk_ui_view_desc;

/** Opens a screen that your module draws. Opening an `id` that the module has open gives that screen again. Call it from the UI task.
    Close it with `dk_ui_view_close`; closing a closed handle does nothing.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen; the runtime copies it
    @return the screen, or NULL when the description is wrong or all DK_UI_VIEWS views of all modules are in use. The runtime logs this one time for the module
    @since 0.20.0 */
dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc);
/** Closes the screen of the module with the `id` of `desc` when it is open, and opens it when it is not. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen
    @return the new screen, or NULL when the call closed one or could not open one
    @since 0.20.0 */
dk_ui_view *dk_ui_view_toggle(dk_ui *ui, const dk_ui_view_desc *desc);

/* The key combinations of the focused control of a page, so that a shortcut does not take them. <dk/ui/controls/focus.h> sets them for you. */
/** One key combination that the focused control of a page uses. */
typedef struct dk_chord {
    uint32_t kind; /**< DK_INPUT_KEY. A shortcut never takes an encoder turn from a view */
    dk_key
        control; /**< a `DK_KEY_*` value; with `group` 1, each key of the group that contains it, such as the TRIG keys */
    uint32_t group; /**< 0: the exact key. 1: the key group of `control` */
    uint32_t set;   /**< the DK_INPUT_FLAG_* bits that must be set */
    uint32_t clear; /**< the flag bits that must be clear; a release has DK_INPUT_FLAG_DOWN here */
} dk_chord;

/** Sets the key combinations of the focused control of `view`. The list replaces the list before it. Call it from the UI task.
    A combination in the list wins over each shortcut. A page shortcut wins over a global one.
    @param view a view from `dk_ui_view_open`
    @param chords the list; it is not copied, so keep it in static memory
    @param count the number of entries, 0 to 64; 0 empties the list
    @param modal not 0: no page or global shortcut works while the page is on top, for example for a confirm window
    @return 0, or an error. DK_E_NOT_FOUND: `view` is not open. DK_E_CONTRACT: `chords` is NULL with a `count` above 0 or not on a 2-byte boundary, or `count` is above 64. On an error the view keeps its list
    @since 0.20.1 */
int32_t dk_ui_view_set_chords(dk_ui_view *view, const dk_chord *chords, uint32_t count,
                              uint32_t modal);

/** The firmware's popup and progress windows are `dk_ui_popup_open` and `dk_ui_progress_open` (<dk/ui/gen/imports.h>). All modules share DK_UI_WINDOWS of them. */
#define DK_UI_WINDOWS 4

/** The number of rows that all modules together can add to SETTINGS with `dk_ui_settings_row`. Do not use that call in a new module: declare `dk_module_menu_row`, a row in the DIGIKIT menu. */
#define DK_UI_SETTINGS_ROWS 4

/** The largest number of characters of the naming screen. */
#define DK_UI_TEXT_INPUT_MAX 15

/** The description of the naming screen of the firmware. */
typedef struct dk_ui_text_input_desc {
    const char *title, /**< the title of the screen */
        *initial; /**< the text at the start, or NULL for an empty text; a longer text is cut to `max_len` */
    uint32_t max_len; /**< the largest number of characters, 1 to DK_UI_TEXT_INPUT_MAX */
    void (*done)(void *arg,
                 const char *text); /**< runs on YES with the text, without spaces at the end */
    void *arg;                      /**< given to `done` */
} dk_ui_text_input_desc;

/** Opens the naming screen of the firmware. NO closes it and does not call `done`. Only one can be open. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen
    @return 0 when it is shown, or when it opens after the release of the key (from a key callback). DK_E_CONTRACT: a wrong description. DK_E_BUSY: a naming screen is open. Or another negative code
    @since 0.10.5 */
int32_t dk_ui_text_input(dk_ui *ui, const dk_ui_text_input_desc *desc);

#endif
