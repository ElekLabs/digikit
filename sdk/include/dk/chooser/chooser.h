/* <dk/chooser/chooser.h>: the slot list, a chooser for a module with numbered slots that files are loaded into (docs/design/ui-rules.md, "The
   chooser component"). Shared source, not a runtime call: the packer links sdk/src/chooser/chooser.c and screen.c when the module
   calls them; the sort, text and path functions are imports of the system package (<dk/chooser/logic.h>). The screen (sdk/src/chooser/screen.h) is one view on the components of <dk/ui/ui.h> and the focus of
   <dk/ui/controls/focus.h>; the flow here uses the listing of <dk/platform/files.h>.

   The flow (every slot is a row, an empty slot too):
     list of slots   YES on a slot that `selectable` names selects it: the whole flow closes and done(arg, slot) runs (no fill);
                     YES on any other slot opens the file browser for that slot;
                     NO closes the list; RIGHT opens the side panel (panel callback; an action there may call dk_chooser_browse);
     file browser    opens in the folder of the slot's `start` file with the cursor on that file (the root, or the last folder, without one);
                     YES on a file calls fill(arg, slot, path), then the whole flow closes and done(arg, slot) runs;
                     NO goes up one folder, out of the browser at the root, back to the list of slots.

   The rules it keeps (ui-rules.md):
     - a folder that is gone is left for the nearest one above it that lists (at last the root); the cursor goes to the file when the listing is complete, by name,
       and only when it is in the listing (otherwise it stays on the first row); at most DK_CHOOSER_ROWS rows are kept, so a file past them is not found;
     - the list opens with the current slot marked and the cursor on it (the cell callback puts the '>' in `left`);
     - YES on a file finishes the flow: every level closes in one step, then done runs, on the page the flow started from;
     - NO goes back one level and changes nothing;
     - LEFT or NO closes the side panel; the file browser looks and keys as the stock sample browser (FUNC pages, FUNC with LEFT or RIGHT walks the folders, the level knob does nothing);
     - fill's error closes the flow and shows its text in a message (the list title and the text); done is not called;
     - the list is drawn from the cell callback on every frame, so a row that changes by itself (a load) shows at once, with no refresh and no timer.

   One chooser exists at a time (statics); a second open reuses it.

     init:       dk_files_open(ctx, &files); dk_ui_open(ctx, &ui); dk_chooser_init(files, ui);
     click:      dk_chooser_open(&desc, current);     desc is static (kept)
     fini:       dk_chooser_fini();

   The chooser keeps the two handles (it takes no module context: the module opens them in its own `init`). Everything runs in the UI task. dk_chooser_open
   returns a negative DK_E_* code when init was not called or failed, and does nothing then. */
#ifndef DK_CHOOSER_H
#define DK_CHOOSER_H
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/files.h>
#include <dk/platform/ui.h>
#include <dk/chooser/logic.h>
#include <dk/ui/controls/chooser_view.h>

#define DK_CHOOSER_E_PATH                                                                          \
    DK_E_SEL_PATH /* the browser's path does not fit 255 bytes: fill is not called, the flow fails with this code */

/** The side panel of one slot. The `panel` callback adds its rows with `dk_chooser_panel_add`. */
typedef struct dk_chooser_panel dk_chooser_panel;

/** The description of a chooser: its slots, its file browser and its callbacks. Keep it in static memory. */
typedef struct dk_chooser_desc {
    const char *title; /* list title */
    int32_t count;     /* slots 0 .. count-1 */
    /* Fills the cell of slot i: the two digits and '>' when it is current, the name and the tail (see <dk/chooser/logic.h>). An empty slot gets a cell too
       (for example the name "-"). Called for the rows on screen each frame: keep it short and pure of effects. */
    void (*cell)(void *arg, int32_t i, int32_t is_current, dk_chooser_cell *out);
    uint32_t root; /* DK_FILES_* root of the browser */
    /* Optional: 1 when YES on slot i selects it. The flow then ends with done(arg, i); fill is not called. */
    int32_t (*selectable)(void *arg, int32_t slot);
    /* Optional: the root-relative path of the file that slot i holds, or NULL or "" for none. The browser for the slot opens in that file's folder with the cursor on it.
       The text may sit in scratch memory: the chooser copies it at once. */
    const char *(*start)(void *arg, int32_t slot);
    /* YES on a file (root-relative path, at most 255 bytes, `size` bytes as the listing gave it, 0 when unknown) for `slot`: the module loads it
       there. Returns the slot for done (>= 0), or a negative error. Required. */
    int32_t (*fill)(void *arg, int32_t slot, const char *path, uint32_t size);
    /* The text of an error (at most 31 characters) for the message; optional (the default is "ERROR -n"). */
    void (*error_text)(void *arg, int32_t code, char *text);
    /* RIGHT on slot i: add side-panel rows with dk_chooser_panel_add (at most four). Optional. */
    void (*panel)(void *arg, int32_t slot, dk_chooser_panel *panel);
    /* The flow finished: the slot fill returned. Every level is closed. Optional. */
    void (*done)(void *arg, int32_t slot);
    void *arg; /* passed to every callback above */
} dk_chooser_desc;

/* Call in `init` with the module's `dk_files` and `dk_ui` handles (dk_files_open, dk_ui_open); the chooser keeps both. DK_OK, or DK_E_MISSING for a NULL handle
   (open then does nothing). */
int32_t dk_chooser_init(dk_files *files, dk_ui *ui);
/* Opens the list. current is the entry to mark (-1: none); the cursor starts on it. DK_OK when opened, a negative DK_E_* code when not. Call from the UI task. */
int32_t dk_chooser_open(const dk_chooser_desc *d, int32_t current);
/* Opens the file browser for `slot` of the open list, as YES on it does for a slot that is not selectable (for a side-panel action such as REPLACE). Does nothing when no list is open. */
void dk_chooser_browse(int32_t slot);
/* Adds a row to a side panel: `label` (copied at the call, cut to 15 characters; NULL is an empty row), and `fn(arg, slot)` that runs on YES on it (the panel is closed then). Fewer than five rows; more are dropped. */
void dk_chooser_panel_add(dk_chooser_panel *panel, const char *label,
                          void (*fn)(void *arg, int32_t slot), void *arg, int32_t slot);
/* Opens the INFO page over `lines` (<dk/ui/controls/chooser_view.h>; kept by pointer, static memory). The page pulls the lines at every draw, wraps them by width, scrolls them, and NO closes it. */
void dk_chooser_info(const dk_chooser_lines *lines);
/* Stops the listing, closes the screen and lets go of the handles; call in `fini`. */
void dk_chooser_fini(void);
#endif
