/* Dialogs. ConfirmWindow and MultiChoiceWindow are make_shared blocks built by hand (0x10 control block, then the object), pushed on the Brain's view manager. The firmware frees them
   in its sweep. One dialog at a time: g_dialog (dialog_slot.h) holds the serial of the open one, who asked for it and its answer function; the answer callback frees the slot, and so does
   the detach callback of the window (a choice cancelled with NO has no answer). The window keeps no pointer into the asker's code: when the asker is unloaded the slot drops its answer function. */
#include <stddef.h>
#include <dk/core/status.h>
#include <dk/platform/ui.h>
#include <dk/platform/ui_text.h>
#include "dk_fw_mem.h"
#include "dk_fw_string.h"
#include "dk_fw_window.h"
#include "answer_queue.h"
#include "dialog_queue.h"
#include "dialog_slot.h"
#include "dialog_windows.h"
#include "fw_block.h"
#include "fw_view.h"
#include "label.h"
#include "message_text.h"
#include "open_refused.h"
#include "owner_unload.h"
#include "poll.h"
#include "refusals.h"
#include "std_fn.h"
#include "view_detach.h"

#define MAX_CHOICE 32

/* ---- dialogs ---------------------------------------------------------------------------------------------------------- */

static ui_dialog_slot g_dialog; /* the one open dialog */
static ui_dialog_queue g_queue; /* the one message that waits for it */
static ui_answers
    g_answers; /* the questions that could not be shown, answered "no" on the next pass */
static uint32_t g_serial;

/* the answer: the window closed itself first, then the slot frees itself and runs the asker's function if the asker is still loaded */
static void inv_answer(const uint32_t *any, int arg)
{
    (void)any;
    ui_dialog_answer(&g_dialog, arg);
}

static void inv_answer_bool(const uint32_t *any, int arg)
{
    inv_answer(any, (arg & 0xff) != 0);
}

/* the window left the view stack (the sweep's detach callback): any way of closing ends the dialog */
static void dialog_gone(uint32_t serial)
{
    ui_dialog_detach(&g_dialog, serial);
}

/* A dialog: its detach callback (any way of closing ends the dialog), then the push; 0 when shown. */
static int show(uint8_t *blk, uint32_t serial)
{
    ui_view_on_detach(blk + 0x10, serial, dialog_gone);
    return ui_push_shared(blk) ? 0 : -1;
}

/* A confirm that cannot be shown because a dialog is open: logged (once for the owner), and answered "no" through `done` on the next UI pass, as the owner, so the module is not left waiting
   (it is never queued to appear later: a question that shows long after its moment is answered by habit). 0 when the answer is queued, DK_E_BUSY when it cannot be (no `done`, the table is full,
   the poll cannot start): the call fails as before. */
static int32_t confirm_busy(uintptr_t owner, dk_ui_confirm_fn *done, void *arg)
{
    ui_open_refused(owner, UI_OPEN_CONFIRM, DK_E_BUSY);
    if (done && ui_poll_start() == 0 && ui_answers_put(&g_answers, owner, done, arg, 0) == 0)
        return 0;
    return DK_E_BUSY;
}

int32_t dk_ui_confirm(dk_ui *ui, const char *title, const char *text, dk_ui_confirm_fn *done,
                      void *arg)
{
    if (ui_dialog_is_open(&g_dialog))
        return confirm_busy(owner_of(ui), done, arg);
    uint8_t *blk = ui_new_block(0x7c, &fw_confirm_cb_vt);
    if (!blk)
        return ui_open_refused(owner_of(ui), UI_OPEN_CONFIRM, DK_E_NOMEM);
    char t[81], x[81];
    cut(t, sizeof t, title);
    cut(x, sizeof x, text);
    uint8_t alloc = 0;
    uint32_t st, sx;
    dk_fw_string_std_string_ctor(&st, t, &alloc);
    dk_fw_string_std_string_ctor(&sx, x, &alloc);
    fn cb = ui_make_fn(0, 0, inv_answer_bool);
    uint32_t serial = ++g_serial;
    dk_fw_window_confirm_ctor(blk + 0x10, &st, &sx, (const std_function *)&cb, 0);
    dk_fw_string_std_string_dtor(&sx);
    dk_fw_string_std_string_dtor(&st);
    ui_dialog_begin(&g_dialog, serial, owner_of(ui), done, arg);
    if (show(blk, serial) != 0) {
        ui_dialog_detach(&g_dialog, serial);
        return ui_open_refused(owner_of(ui), UI_OPEN_CONFIRM, DK_E_NOMEM);
    }
    return 0;
}

/* ---- the message ------------------------------------------------------------------------------------------------------ */

/* The control block, the object (the constructor copies both lines; our strings go right after it), the countdown that would close the window by itself set to 0 (the
   user closes it: the key handler is the stock one), the detach callback and the push. -1 when a dialog is open or out of memory; the window keeps no pointer into our code. */
static int32_t message_show(const char *line1, const char *line2)
{
    if (ui_dialog_is_open(&g_dialog))
        return -1;
    uint8_t *blk = ui_new_block(sizeof(MessageWindow), &fw_message_cb_vt);
    if (!blk)
        return -1;
    char a[UI_MSG_TEXT], b[UI_MSG_TEXT];
    ui_message_cut(a, sizeof a, line1);
    ui_message_cut(b, sizeof b, line2);
    uint8_t alloc = 0;
    uint32_t sa, sb;
    dk_fw_string_std_string_ctor(&sa, a, &alloc);
    dk_fw_string_std_string_ctor(&sb, b, &alloc);
    uint32_t serial = ++g_serial;
    dk_fw_window_message_ctor(blk + 0x10, &sa, &sb);
    ((MessageWindow *)(blk + 0x10))->countdown = 0;
    dk_fw_string_std_string_dtor(&sb);
    dk_fw_string_std_string_dtor(&sa);
    ui_dialog_begin(&g_dialog, serial, 0, 0, 0);
    if (show(blk, serial) != 0) {
        ui_dialog_detach(&g_dialog, serial);
        return -1;
    }
    return 0;
}

int32_t dk_ui_message(dk_ui *ui, const char *line1, const char *line2)
{
    (void)ui;
    if (message_show(line1, line2) == 0)
        return 0;
    if (!ui_dialog_is_open(&g_dialog))
        return -1; /* out of memory */
    if (ui_poll_start() != 0)
        return -1;
    ui_dialog_queue_put(&g_queue, line1, line2);
    return 0;
}

/* Once per UI pass (poll.c): the message that waited opens when the dialog before it has gone. */
void ui_dialog_windows_pass(void)
{
    ui_answers_run(&g_answers);
    if (!ui_dialog_queue_pass(&g_queue, ui_dialog_is_open(&g_dialog)))
        return;
    const ui_dialog_queue *m = ui_dialog_queue_take(&g_queue);
    if (m)
        message_show(m->line1, m->line2);
}

uint32_t ui_dialog_windows_pending(void)
{
    return (uint32_t)ui_dialog_queue_pending(&g_queue) + ui_answers_pending(&g_answers);
}

/* The text of a choice item, up to DK_UI_LIST_TEXT - 1 characters. An item "NAME\tREST" has its REST start at pixel `col` (the width of the longest NAME of the
   choice; with col -1 only the NAME is written, to measure it), so the rests of the items line up in the proportional list font (to the nearest 3 pixels: the popup draws a box for the PAD character). */
static void choice_item(char *buf, uint32_t size, const char *item, int col)
{
    uint32_t n = 0;
    while (item && item[n] && item[n] != '\t' && n + 1 < size) {
        buf[n] = item[n];
        n++;
    }
    buf[n] = 0;
    if (!item || item[n] != '\t' || col < 0)
        return;
    const char *r = item + n + 1;
    n = (uint32_t)dk_ui_pad_spaces(buf, (int)n, (int)size, col);
    for (; *r && n + 1 < size; r++)
        buf[n++] = *r;
    buf[n] = 0;
}

/* The stock constructor starts the selection (u32 at object +0x9c, `selected` of cf.window.struct.MultiChoiceWindow) at 0; the key handler, the
   paint and the callback read only that field, so a store after the constructor is the start. */
#define CHOICE_SELECTED offsetof(MultiChoiceWindow, selected)

int32_t dk_ui_choice_at(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                        int32_t start, dk_ui_choice_fn *done, void *arg)
{
    if (!items || n <= 0 || n > MAX_CHOICE)
        return -1;
    /* a choice that cannot be shown is logged and fails: its `done` has no value for "cancelled" (NO calls nothing), so none is called */
    if (ui_dialog_is_open(&g_dialog))
        return ui_open_refused(owner_of(ui), UI_OPEN_CHOICE, DK_E_BUSY);
    uint8_t *blk = ui_new_block(0xd8, &fw_choice_cb_vt);
    uint32_t *strs = (uint32_t *)ui_fw_new(4 * (uint32_t)n);
    if (!blk || !strs)
        return ui_open_refused(owner_of(ui), UI_OPEN_CHOICE, DK_E_NOMEM);
    uint8_t alloc = 0;
    char buf[DK_UI_LIST_TEXT];
    int col = 0;
    for (int i = 0; i < n; i++) {
        choice_item(buf, sizeof buf, items[i], -1);
        if (dk_ui_px_of(buf) > col)
            col = dk_ui_px_of(buf);
    }
    for (int i = 0; i < n; i++) {
        choice_item(buf, sizeof buf, items[i], col);
        dk_fw_string_std_string_ctor(&strs[i], buf, &alloc);
    }
    uint32_t vec[3] = {(uint32_t)strs, (uint32_t)(strs + n), (uint32_t)(strs + n)};
    uint32_t st;
    cut(buf, DK_UI_ROW, title);
    dk_fw_string_std_string_ctor(&st, buf, &alloc);
    fn cb = ui_make_fn(0, 0, inv_answer);
    uint32_t serial = ++g_serial;
    dk_fw_window_multichoice_ctor(blk + 0x10, vec, &st, (const std_function *)&cb, 1);
    *(uint32_t *)(blk + 0x10 + CHOICE_SELECTED) = (start >= 0 && start < n) ? (uint32_t)start : 0;
    dk_fw_string_std_string_dtor(&st);
    for (int i = 0; i < n; i++)
        dk_fw_string_std_string_dtor(&strs[i]);
    dk_fw_mem_free((uint8_t *)strs);
    ui_dialog_begin(&g_dialog, serial, owner_of(ui), done, arg);
    if (show(blk, serial) != 0) {
        ui_dialog_detach(&g_dialog, serial);
        return ui_open_refused(owner_of(ui), UI_OPEN_CHOICE, DK_E_NOMEM);
    }
    return 0;
}

int32_t dk_ui_choice(dk_ui *ui, const char *title, const char *const *items, int32_t n,
                     dk_ui_choice_fn *done, void *arg)
{
    return dk_ui_choice_at(ui, title, items, n, 0, done, arg);
}

int32_t dk_ui_toast(dk_ui *ui, const char *text)
{
    (void)ui;
    char buf[DK_UI_TOAST + 1];
    cut(buf, sizeof buf, text);
    dk_fw_window_toast(dk_fw_window_ui_states(), "%s", buf);
    return 0;
}

void ui_dialog_windows_drop_owner(uintptr_t owner)
{
    ui_dialog_drop_owner(&g_dialog, owner);
    ui_answers_drop_owner(&g_answers, owner);
}
