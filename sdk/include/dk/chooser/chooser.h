/**
 * @file dk/chooser/chooser.h
 *
 * The chooser is a screen with a list of numbered slots and a file browser that loads a file into a slot.
 *
 * Use it when your module keeps files in slots. You give a `dk_chooser_desc` with the number of slots and the functions that draw a slot and load a file.
 * Call `dk_chooser_init` in `init`, `dk_chooser_open` when the user asks for the list, and `dk_chooser_fini` in `fini`. Call all of them from the UI task.
 * For a sample pool, use <dk/sample/picker.h>.
 *
 * In the list, every slot is a row. YES on a slot selects it, or opens the file browser for it. RIGHT opens the side panel, and NO closes the list.
 * In the browser, YES on a file loads it and closes the chooser. NO goes up one folder, then back to the list.
 * FUNC with UP or DOWN moves one page, and FUNC with LEFT or RIGHT walks the folders. RIGHT on a file opens a panel with SELECT and INFO.
 * The browser starts at the file of the slot. When that folder is gone, it starts at the nearest folder above it that exists.
 *
 * The chooser is source code in the SDK: the module build links it into your module.
 * Limits: a module has one chooser. A folder shows at most 128 rows, then "+N MORE".
 */
#ifndef DK_CHOOSER_H
#define DK_CHOOSER_H
/* For maintainers: the flow is sdk/src/chooser/chooser.c, the screen sdk/src/chooser/screen.c (on <dk/ui/controls/chooser_view.h>); the sort, text and path functions are imports of the system
   package (<dk/chooser/logic.h>). The rules are in docs/design/ui-rules.md, "The chooser component". */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/files.h>
#include <dk/platform/ui.h>
#include <dk/chooser/logic.h>
#include <dk/ui/controls/chooser_view.h>

#define DK_CHOOSER_E_PATH                                                                          \
    DK_E_SEL_PATH /**< a path does not fit 255 bytes: `fill` is not called. For a file, the chooser closes with this error; for a folder, the list shows it */

/** The side panel of one slot. Your `panel` function adds its rows with `dk_chooser_panel_add`. */
typedef struct dk_chooser_panel dk_chooser_panel;

/** The description of a chooser. Keep it in static memory. All functions run in the UI task and get `arg`. */
typedef struct dk_chooser_desc {
    const char *title; /**< the title of the list; the screen shows at most 31 characters */
    int32_t count;     /**< the number of slots, numbered from 0 */
    /** Writes the row of slot `i`: the number (with '>' when `is_current`), the name and the text at the right. It runs for each row on the screen in each draw: keep it short and change nothing. Required. */
    void (*cell)(void *arg, int32_t i, int32_t is_current, dk_chooser_cell *out);
    uint32_t root; /**< where the browser starts: a `DK_FILES_*` root */
    /** Returns 1 when YES on the slot selects it. The chooser then closes and calls `done`, and not `fill`. NULL: YES always opens the browser. */
    int32_t (*selectable)(void *arg, int32_t slot);
    /** Returns the path, from the root, of the file in the slot, or NULL or "" for none. The browser starts at that file. The chooser copies the text at once. Without a file, the browser starts in the folder it showed last. Can be NULL. */
    const char *(*start)(void *arg, int32_t slot);
    /** Loads the file into the slot. `path` is from the root (255 bytes at most) and `size` is in bytes, 0 when unknown. Return the slot (0 or more) for `done`, or a negative error: the chooser then closes and shows a message. Required. */
    int32_t (*fill)(void *arg, int32_t slot, const char *path, uint32_t size);
    /** Writes the text for your error code into `text` (31 characters at most). NULL, or an empty text: the message shows "ERROR -n". */
    void (*error_text)(void *arg, int32_t code, char *text);
    /** Runs on RIGHT on a slot: add rows with `dk_chooser_panel_add`. NULL: no side panel. */
    void (*panel)(void *arg, int32_t slot, dk_chooser_panel *panel);
    /** Runs after the chooser closed, with the selected slot or the slot that `fill` returned. It does not run after NO or an error. Can be NULL. */
    void (*done)(void *arg, int32_t slot);
    void *arg; /**< given to every function above */
} dk_chooser_desc;

/**
 * Sets up the chooser. Call it in `init`.
 * @param files your file handle, from `dk_files_open`; the chooser keeps it
 * @param ui your screen handle, from `dk_ui_open`; the chooser keeps it
 * @return `DK_OK`, or `DK_E_MISSING` when a handle is NULL; then `dk_chooser_open` does nothing
 */
int32_t dk_chooser_init(dk_files *files, dk_ui *ui);
/**
 * Opens the list of slots. Call it from the UI task. A second call uses the same screen.
 * @param d the description; static memory
 * @param current the slot to mark, with the cursor on it; -1 for none
 * @return `DK_OK`, or a negative code: `DK_E_STATE` without `dk_chooser_init`, `DK_E_CONTRACT` without `d`, `cell` or `fill`, or the error of the screen
 */
int32_t dk_chooser_open(const dk_chooser_desc *d, int32_t current);
/**
 * Opens the file browser for a slot, as YES on the slot does. Use it in a side panel function, for example for REPLACE.
 * It does nothing when the chooser is closed or the slot does not exist.
 */
void dk_chooser_browse(int32_t slot);
/**
 * Adds a row to the side panel. Call it from your `panel` function. A panel has at most 4 rows; more are dropped.
 * @param panel the panel that your `panel` function got
 * @param label the text of the row, 15 characters at most. The call does not copy the text: give a string literal or static memory
 * @param fn runs on YES on the row, after the panel closed; can be NULL
 * @param arg given to `fn`
 * @param slot given to `fn`
 */
void dk_chooser_panel_add(dk_chooser_panel *panel, const char *label,
                          void (*fn)(void *arg, int32_t slot), void *arg, int32_t slot);
/** Opens the INFO page with your lines. `lines` must be in static memory. NO closes the page. See `dk_chooser_view_set_info`. */
void dk_chooser_info(const dk_chooser_lines *lines);
/** Stops the file listing, closes the screen and drops the two handles. Call it in `fini`. */
void dk_chooser_fini(void);
#endif
