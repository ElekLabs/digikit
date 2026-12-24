/* <dk/platform/ui.h>: menus, lists and dialogs on the device screen. Hand-written.
   The calls are device-agnostic. core/ui implements them for each device with the firmware's own views. The prototypes of the generated calls are in
   <dk/shared/imports.h> (included here); this header adds the menu descriptor, the flags and the two calls that need typed pointers.

   `dk_ui_open(ctx, &ui)` in `init` gives the UI handle, or DK_E_MISSING when core/ui is not in the image: the module then loads and decides whether
   it can run without menus. The calls that make an object or a dialog take the handle first: dk_ui_menu_new, dk_ui_confirm, dk_ui_choice,
   dk_ui_toast and dk_ui_tick. The calls that work on a menu take the menu: dk_ui_menu_open/close/select/refresh/is_open, the rows
   dk_ui_menu_add_text/add_action/add_submenu/add_toggle/add_value and dk_ui_menu_check/checked. An action or change callback is a
   `dk_ui_action_fn`: `void (void *arg, int32_t value)`; `dk_ui_menu_add_action(menu, text, run, arg, value)` gives it the pointer `arg` and the `value`
   the row was added with. The module's settings menu is the `menu` field of `dk_module`: `void menu(dk_module_ctx *ctx, dk_ui_menu *menu)`.

   A menu is built once and kept. Its fill function adds the rows each time the menu opens or is refreshed:

     static void fill(dk_ui_menu *m, void *arg) {
         dk_ui_menu_add_action(m, "APPLY", apply, arg, 0);
         dk_ui_menu_add_toggle(m, "LOUD", &loud, loud_changed, arg);
     }
     static const dk_ui_menu_desc main_desc = {.name = "MyMenu", .title = "MY MODULE", .fill = fill};
     dk_ui_menu_open(dk_ui_menu_new(ui, &main_desc));

   Lifetime rules:
   - Text is copied when a row is added or a dialog opens. The caller may reuse its buffers.
   - `arg` is kept and passed to the callbacks later, after the opening function has returned.
     It must point at static or module memory, never at the stack.
   - Callbacks run on the UI task. A dialog's callback runs after the dialog has closed.
   - Dialogs free themselves after they close. A menu is detached when the module that built it unloads or reloads (its memory is freed in a later stage).
   - A menu keeps its descriptor, `fill` and `arg` while its module is loaded. When the module unloads, core/ui closes the menu if it is open, drops the descriptor, every
     row callback and value pointer, and the submenu rows that open it: no call reaches the module's code after that. The firmware view of the menu stays in the heap for now.
     A module whose settings page is open in the DIGIKIT menu is not unloaded or reloaded meanwhile (DK_E_RELOAD_MENUS until the page is left). Every arg, callback and descriptor
     a module passes must still point at its own memory (static data or code of the module), never at the stack or at a heap block that is freed later. At most 48 menus of
     unloadable modules exist at once. `dk_ui_menu_new` returns NULL when `ui` is not a live handle (its dk_ui_open failed) and, beyond that
     limit (logged once, DK_LOG_MENU), when the table is full: build a menu once, in `menu` or `init`, never on every settings open.

   A module with settings sets the `menu` field of `dk_module`. The DIGIKIT menu shows SETTINGS... for the loaded module and calls it only when the user
   opens it; it adds the rows of that menu:

     static void menu(dk_module_ctx *ctx, dk_ui_menu *m) { dk_ui_menu_add_action(m, "RESET", reset, 0, 0); }

   The calls are imports of the module (sdk/sdk.toml, requires core/ui). When core/ui is not in the
   image the module still loads: `dk_ui_open` returns DK_E_MISSING, and the other calls return a failure value
   (dk_ui_menu_new NULL, the calls with a result a negative code, dk_ui_menu_checked and dk_ui_menu_is_open 0) or do nothing.

   Keys: YES runs a row's action, flips a toggle, or (in a list with a check function) toggles the
   row's check mark. The encoder changes a value row; changed is called only when the value moves.
   In a list, RIGHT opens the side panel; choosing a panel row closes the panel, then runs the row.
   LEFT or NO closes the panel. NO on a menu goes back. */
#ifndef DK_PLATFORM_UI_H
#define DK_PLATFORM_UI_H
#include <stdint.h>
#include <dk/shared/imports.h>
#include <dk/platform/canvas.h>
#include <dk/platform/input_event.h>
#include <dk/shared/keys.h>

/* Label limits include the terminator. Plain text rows in a list scroll when selected. */
#define DK_UI_ROW 24
#define DK_UI_LIST_TEXT 80
/* Characters a toast shows. */
#define DK_UI_TOAST 32

/* Adds the rows of a menu or of a list's side panel. */
typedef void dk_ui_fill_fn(dk_ui_menu *m, void *arg);

/* Menu flags. */
enum {
    DK_UI_TEXT_PAGE = 1, /* rows are text to read: no highlighted row, the keys scroll */
    DK_UI_LIST = 2,      /* a dense list with a title bar, a check column and a side panel */
    DK_UI_WIDE =
        4, /* a menu page with a full-width title bar and full-width rows (a list without check marks or side panel) */
};

/** The description of a menu or list on the firmware's own screens. */
typedef struct dk_ui_menu_desc {
    const char *name;    /* view name, for logs */
    const char *title;   /* shown in the title */
    uint32_t flags;      /* DK_UI_* */
    dk_ui_fill_fn *fill; /* adds the rows */
    void *arg;           /* passed to fill, panel, check and back */
    /* DK_UI_LIST only. Each may be 0. */
    const char *empty; /* text shown when the list has no rows */
    void (*panel)(dk_ui_menu *panel, int32_t row,
                  void *arg);                          /* RIGHT on row: add the side-panel rows */
    void (*check)(void *arg, int32_t row, int32_t on); /* YES on row toggled its check mark */
    int32_t (*back)(void *arg);                        /* NO on the list: return 1 to stay open */
} dk_ui_menu_desc;

/* Make a menu from a descriptor; NULL when out of memory. `desc` must stay valid: it is kept. Context: ui. Since api 2.11. */
dk_ui_menu *dk_ui_menu_new(dk_ui *ui, const dk_ui_menu_desc *desc);

/* A choice of `n` items. `done(arg, index)` gets the index; NO closes the dialog without calling `done`. Returns 0 when shown, a negative code when not
   (out of memory, or another dialog is open: DK_E_BUSY; `done` is then not called, as for NO). The refusal is logged once (`UI_OPEN_REFUSED`). `title` is cut to DK_UI_ROW - 1 (23) characters and every item to DK_UI_LIST_TEXT - 1 (79); the stock popup shows what fits.
   A tab in an item starts a second column: "NAME\tREST" is drawn with REST at the same pixel column in every item (core/ui pads the shorter NAMEs). Context: ui. Since api 2.11. */
int32_t dk_ui_choice(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                     dk_ui_choice_fn *done, void *arg);

/* Like dk_ui_choice, and the popup opens with item `start` selected; an index outside 0..n-1 selects item 0. Context: ui. Since runtime 0.13.3. */
int32_t dk_ui_choice_at(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                        int32_t start, dk_ui_choice_fn *done, void *arg);

/* The other dialogs are in <dk/shared/imports.h>:
     int32_t dk_ui_confirm(ui, title, text, done, arg)   YES or NO; done(arg, yes) gets 1 for YES, 0 for NO. title and text: up to 80 characters each.
                                                         While another dialog is open the question is not shown (it could appear long after its moment): it is logged
                                                         (`UI_OPEN_REFUSED`, once) and `done(arg, 0)` is called on the next UI pass, as the module, so a module that waits
                                                         for the answer gets "no". Not called when the module unloads first. Returns 0 then; a negative code when that cannot be
                                                         arranged (no `done`, no memory).
     int32_t dk_ui_message(ui, line1, line2)             the stock Message window: two centred lines (cut to about 25 characters) that the user dismisses with
                                                         YES or NO; no answer. Waits for an open dialog and opens after it (one waits at most).
     int32_t dk_ui_toast(ui, text)                       a short message on the main screen that goes away by itself (hidden while a menu or dialog is open).
   Rows are added from a fill function. In a list, the row number (from 0, in the order added) is the `row` argument of panel and check;
   dk_ui_menu_select puts the cursor on a row before dk_ui_menu_open, so a list starts on its current choice (dk_ui_menu_open keeps the cursor row;
   a text page opens at its first row). dk_ui_menu_refresh fills again; the selection stays on the same row when it can. dk_ui_menu_add_toggle: ON/OFF,
   `*value` is read when drawn, `changed` gets the new value after `*value` is written. dk_ui_menu_add_value: a number from `min` to `max` changed by the
   encoder. dk_ui_menu_check / dk_ui_menu_checked: the check marks of a DK_UI_LIST.

   A timer in the UI task, `dk_ui_tick(ui, fn, arg, period_ms)`: fn(arg) runs about every period_ms, in the same task as the fill and action callbacks,
   so it may call dk_ui_menu_refresh and read module state without a lock. Use it to redraw a screen that shows a change nobody triggers with a key
   (a load that is still running). Rules:
   - The accuracy is the UI loop (about 8 ms) at best; a callback runs late when the task is busy. Do not count calls: read the state.
   - Keep fn short. It runs between key events and delays them. It must not wait.
   - fn and arg stay in use: static module code and memory, never the stack.
   - A timer is identified by (fn, arg). Calling again with the same pair changes its period (the next call is one period away).
     period_ms 0 stops it, also from inside fn; stopping a timer that does not run is not an error. Stop the timer when its screen
     closes: a running timer costs a call per period.
   - Room for 4 timers in the image, shared by all modules. A longer period than 1,000,000 ms is cut.
   Returns 0 when set or stopped, a negative code when it could not be (fn 0, or the table is full); the refusal is logged once (`UI_OPEN_REFUSED`).
   fn runs as the module that set the timer: what it logs and the service calls that check their caller are the module's. */

/* ---- Module screens ----
   `dk_ui_view_open(ui, &desc)` opens a screen the module draws. Context: ui. Returns a handle, or NULL when the desc is refused or the pool is full (room for
   DK_UI_VIEWS views in the image, shared by all modules); a NULL is logged once for the module (`UI_OPEN_REFUSED`, with DK_E_CONTRACT for a wrong desc and DK_E_BUSY when the pool is full).
   Every callback of the desc (draw, input, closed, tick) runs as the module: what it logs, the service calls that check their caller and a crash record are the module's.
   The desc, in this order (the first field is `size`: set it to `sizeof (dk_ui_view_desc)`; a size other than the one this runtime knows is refused, and the pool reads only what `size` covers):
   - `size`, `id`: the identity of the view. `id` is a NUL-terminated string in module memory (like `arg`: static, never the stack); a desc with no `id` is refused.
     Opening an `id` that the same module has open gives that view again (nothing new is opened): a module need not remember whether its page is open. A view that is closing
     does not count. `dk_ui_view_toggle(ui, &desc)` closes the view of this module with this `id` when it is open and opens it when it is not (one key that shows and hides a page); it returns the new view, or NULL when it closed one.
   - `flags`: DK_UI_VIEW_OVERLAY: the view is drawn over the stock screen and every key goes on to the stock views (`input` is not called). Without the flag the view
     covers the screen and gets the keys first: `input` returns 1 when it used the key. For a key it returns 0 for, or a view with no `input`, see "A key the view does not use".
   - `draw(arg, canvas)` runs for every frame while the view is open (<dk/platform/canvas.h>). The canvas of a full-screen view is cleared before `draw`; an overlay's is not (it draws over the stock screen).
   - `input(arg, event)`: keys and encoder turns, as a `dk_input_event` (<dk/platform/input_event.h>): DK_INPUT_KEY with the logical key (<dk/shared/keys.h>) and `flags`, the firmware's own bits of the
     event (DK_INPUT_FLAG_DOWN is set for a press and clear for a release; DK_INPUT_FLAG_FUNC, DOUBLE, REPEAT, TAP, HOLD, LONG_HOLD; a repeat is a press with REPEAT, a release that ends a tap has TAP) and
     no others (a release made up at close has none), or DK_INPUT_ENCODER with the encoder (0 = A to 7 = H, DK_INPUT_ENCODER_LEVEL for the level encoder), the signed encoder counts and the coarse flag
     (`flags` is DK_INPUT_FLAG_FUNC while FUNC is held, else 0). It returns 1 when it used a key (0 passes it on to the default below); a turn is always used, so it does not edit what the view covers.
     A full-screen view takes every turn, with or without `input` (without it the turn is dropped); an overlay passes every turn on and gets no events. A key the device gives no name is not passed to the view; it goes on to the stock views below, as stock does.
   - `closed(arg)` runs once, after the view left the screen: after `dk_ui_view_close`, or when the system closed it. It may open a view again.
   - `arg`: kept, as is `id`: static or module memory, never the stack.
   - `tick(arg)` and `tick_ms`: the page's own timer. While the view is open `tick` runs about every `tick_ms` milliseconds, in the UI task, as the module (the same accuracy and rules as `dk_ui_tick` above), and
     stops when the view closes or the module unloads. It uses none of the four timers of `dk_ui_tick`. A desc with a `tick` and a `tick_ms` of 0 is refused; a period over 1,000,000 ms is cut.
   `dk_ui_view_close` with the handle closes the view. Closing a handle twice, or after `closed`, does nothing. A view is closed for you when its module unloads
   (without a `closed` call, as the module is gone), so a module with views stays unloadable. `desc` is copied. Callbacks run in the UI task and must be short.
   A key the view does not use (`input` returned 0 for the press, or the view has no `input`): the pool applies one default by logical key. A press whose callback queued an action (an open or a close, which wait for the release) counts as used.
   - Stopped (nothing below sees the press, the repeats or the release): the view hears the press only, never a repeat or the release, and a close makes no release for it. TRIG1 to TRIG16, UP, DOWN, LEFT, RIGHT, YES, the encoder pushes and LEVEL_PUSH.
   - NO closes the view and stops: the close is asked at once, and the press, its repeats and its release are taken (the view hears the press only), so nothing below hears NO: the stock screen under the
     page would close a menu as well. A view with no `input`, or an `input` that returns 0 for NO, is a page that NO leaves; a view that uses NO (returns nonzero) steps back its own way.
   - Closes the view and passes on: the parameter page keys (PAGE_TRIG, SRC, FLTR, AMP, FX, MOD) and SETTINGS. The close is asked at once, not at the release, and the key is not claimed, so the stock
     screen gets both the press and the release: the page key changes the stock page, and SETTINGS reaches an open SETTINGS menu below.
   - Passes on, to the stock views below: every other key (TRK, FUNC, PLAY, STOP, RECORD, PTN, SONG, PAGE, KEYBOARD, PRESET, TEMPO) and a key with no name. Transport, TRK + TRIG and FUNC combinations work as in stock.
   A view that is closing (it is still on the stack until the firmware sweeps it) does not call the module: it applies the same default as a view without `input`, so PLAY pressed right after a page key that closed the view reaches the firmware and a TRIG is still stopped; close-and-pass and close-and-stop do not ask for a close again. With two full-screen views open, a page key closes both: the press stays unclaimed, so the walker offers it to the view below, as stock closes every stacked menu. FUNC + NO behaves as NO. An overlay has no default: every key goes on.
   When core/input's key table is missing or too old, FUNC reads as not held and `KEY_CAPTURE_ABSENT` is logged once.
   A view gets the repeats and the release of every key whose press it took, whichever view is on top when the key comes up, and no release of a key whose press it did not take. When the view
   closes with a key it took still down, `input` gets that key's release first (with `flags` 0, no bit: it is not a tap), while the view is still valid (it opens no view then); the real release that follows is not
   delivered. An `input` returning 1 for a press takes the key. */
/* DK_UI_VIEW_OVERLAY and DK_UI_VIEWS are declared in sdk/decl and generated into <dk/input/gen/input_consts.h> (included by <dk/platform/input_event.h>). */

/** The description of a screen that the module draws. */
typedef struct dk_ui_view_desc {
    uint32_t size;  /* sizeof (dk_ui_view_desc) */
    const char *id; /* the identity of the view for its module; required */
    uint32_t flags; /* DK_UI_VIEW_* */
    void (*draw)(void *arg, const dk_canvas *canvas); /* required */
    int32_t (*input)(void *arg,
                     const dk_input_event *event); /* 0 or a function; full screen only; 1 = used */
    void (*closed)(void *arg);                     /* 0 or a function */
    void *arg;                                     /* passed to every callback */
    void (*tick)(void *arg);                       /* 0 or a function: the page's own timer */
    uint32_t tick_ms; /* the period of `tick`, above 0 when there is one */
} dk_ui_view_desc;

/** Opens a screen that the module draws. Opening an `id` that the module has open gives that screen again. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen; the runtime copies it
    @return the screen, or NULL when it cannot open (for example a wrong description or no free screen). The runtime logs this once for the module
    @since 0.20.0 */
dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc);
/** Closes the screen of the module with the `id` of `desc` when it is open, and opens it when it is not. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen
    @return the new screen, or NULL when the call closed one or could not open one
    @since 0.20.0 */
dk_ui_view *dk_ui_view_toggle(dk_ui *ui, const dk_ui_view_desc *desc);

/* ---- The chords of a page's focused control ----
   A view tells core/ui which key combinations its focused control acts on, so that a shortcut does not take them from it (docs/plans/shortcuts.md 8.6a, 8.8c). The control owns its list; the module (or the focus of
   <dk/ui/controls/focus.h>, which calls this for it) pushes it when the focus changes. A chord is one `dk_chord`: */
typedef struct dk_chord {
    uint32_t
        kind; /* a `dk_input_kind`: DK_INPUT_KEY for a key (a turn, DK_INPUT_ENCODER, is never taken from a view by a shortcut) */
    dk_key
        control; /* a `dk_key` for a key (with `group` 1 any key of the group that holds it, as the device has it: the TRIG keys, the page keys, the encoder pushes); the encoder for a turn */
    uint32_t group; /* 0 the exact key, 1 the key group of `control` */
    uint32_t
        set; /* flag bits of the event that must be set (the DK_INPUT_FLAG_* bits of `dk_input_event.flags`: down 1, func 2, double 4, repeat 8, tap 16, hold 32, long hold 64) */
    uint32_t
        clear; /* flag bits that must be clear: a release is a chord with `clear` = DK_INPUT_FLAG_DOWN */
} dk_chord;

/* Keep `count` chords at `chords` as the list of `view`, and `modal`: while the page is on top no page or global shortcut fires at all (a confirm or choice window takes every key). The list replaces the
   earlier one (an empty list is `count` 0); core/ui keeps the pointer, so the list is static module memory, never the stack; it is forgotten when the view closes. At a press the shortcuts service lets the
   focused control's chord win over every shortcut, a page's shortcut over a global one, and nothing fire under a modal page. Returns 0; DK_E_NOT_FOUND when `view` is not an open view of core/ui, and
   DK_E_CONTRACT when `chords` is NULL with a `count`, not even, or `count` is above 64; the refusal is logged (`UI_OPEN_REFUSED`) and the view keeps the list it had. Context: ui. Since runtime 0.20.1. */
int32_t dk_ui_view_set_chords(dk_ui_view *view, const dk_chord *chords, uint32_t count,
                              uint32_t modal);

/* ---- Stock popup and progress windows ----
   Two more firmware windows (finding 188), pushed like the dialogs, each held by a handle that the caller closes itself: there is no cleanup macro, and a module never frees a window.
     dk_ui_popup *dk_ui_popup_open(ui, text)       the stock Popup: a short box with `text` (23 characters at most) that closes by itself after the firmware's timeout;
                                                   NO closes it on the Digitakt II and Digitone II (the stock key handler), on the
                                                   Syntakt that is open until the device test has shown it; every other key is
                                                   swallowed while it is open. NULL when out of memory or no handle is free.
     void dk_ui_popup_close(popup)                 closes it before its timeout. The handle stays valid until the firmware has removed the window, however it closed (timeout, NO or this
                                                   call), so closing a popup that closed itself is a no-op.
     dk_ui_progress *dk_ui_progress_open(ui, title) the stock Progress: a box with `title` (23 characters at most) and a bar at 0 of 1. It takes every key and never closes by itself:
                                                   the owner must close it (a module that forgets leaves the screen blocked until it unloads, which closes it).
     void dk_ui_progress_set(progress, value, max) the bar shows value / max and the window redraws. value is held to 0..max (below 0 empty, above max full); max < 1 is an
                                                   empty bar; a max above 1048575 is scaled down with value (same proportion), so nothing overflows.
     void dk_ui_progress_close(progress)           closes it.
   Release is close, then the firmware's own sweep runs the window's destructor and frees it (finding 188, section 5); nothing is pushed, popped or closed from a destructor or a detach
   callback. Room for DK_UI_WINDOWS popups and progress windows together, shared by all modules; a window of a module that unloads is closed. Context: ui. Since runtime 0.18.2. */
#define DK_UI_WINDOWS 4

/* ---- A row in SETTINGS ----
   `dk_ui_settings_row(ui, text, open, arg)`, in `init` only: adds a row `text` (up to DK_UI_ROW - 1 characters) at the end of the SETTINGS list.
   `open(arg)` runs on YES, in the UI task. Rows are in load order, after the rows of the DIGIKIT menu. Room for DK_UI_SETTINGS_ROWS rows in the image.
   The row goes away when the module or service unloads. The owner is a module or a service file: its record name keys the row. Returns 0, DK_E_CONTRACT (no `text` or `open`, or a `ui` that is
   not an owner's handle: the core handle of dk_ui_core_handle has no record, so no row) or DK_E_NOMEM (no room). */
#define DK_UI_SETTINGS_ROWS 4

/* ---- The stock naming screen ----
   `dk_ui_text_input(ui, &desc)` opens the firmware's own text entry. `done(arg, text)` runs on YES only, with the text as edited (trailing blanks
   removed); NO closes the screen and calls nothing. `title` is the prompt, `initial` the text to start from (NULL: empty; longer than `max_len`: cut).
   `max_len` is 1 to DK_UI_TEXT_INPUT_MAX and must fit the screen. One entry screen at a time. Context: ui.
   Returns 0 when shown, DK_E_CONTRACT (the desc is wrong) or DK_E_BUSY (a text input is open) or another negative code; a refusal is logged once (`UI_OPEN_REFUSED`).
   `done` runs as the module. */
#define DK_UI_TEXT_INPUT_MAX 15

/** The description of the stock naming screen. */
typedef struct dk_ui_text_input_desc {
    const char *title;                         /**< the prompt */
    const char *initial;                       /**< the text at the start; NULL is empty */
    uint32_t max_len;                          /**< 1 to DK_UI_TEXT_INPUT_MAX characters */
    void (*done)(void *arg, const char *text); /**< runs on YES with the text */
    void *arg;                                 /**< passed to `done` */
} dk_ui_text_input_desc;

/** Opens the firmware's own naming screen. NO closes it and does not call `done`. Call it from the UI task.
    @param ui the handle from `dk_ui_open`
    @param desc the description of the screen
    @return 0 when shown, or when it will show after the release of the key (in a key callback); DK_E_CONTRACT for a wrong description; DK_E_BUSY when a text input is open; or another negative code
    @since 0.10.5 */
int32_t dk_ui_text_input(dk_ui *ui, const dk_ui_text_input_desc *desc);

#endif
