/* Host test of a confirm and a choice asked while a dialog is open: dialog_windows.c itself, with its slot, its answer queue and its refusal log. The dialog that is open is put
   into the slot directly, since opening one needs the firmware's constructors. The firmware calls are local fakes that count, so a call that opens something is seen. The
   exported names are renamed: the other tests of this library link the fake SDK of src/lib.rs under the same names. */
#pragma GCC diagnostic ignored "-Wpointer-to-int-cast"
#pragma GCC diagnostic ignored "-Wint-to-pointer-cast"
#pragma GCC diagnostic ignored "-Wunused-parameter"
#include <stdint.h>
#include <string.h>

#define dk_ui_confirm dw_ui_confirm
#define dk_ui_choice dw_ui_choice
#define dk_ui_choice_at dw_ui_choice_at
#define dk_ui_message dw_ui_message
#define dk_ui_toast dw_ui_toast
#define ui_dialog_windows_drop_owner dw_dialog_windows_drop_owner
#define ui_dialog_windows_pass dw_dialog_windows_pass
#define ui_dialog_windows_pending dw_dialog_windows_pending
#define ui_new_block dw_new_block
#define ui_push_shared dw_push_shared
#define ui_fw_new dw_fw_new
#define ui_fn_manager dw_fn_manager
#define ui_poll_start dw_poll_start

/* The firmware headers first: their declarations carry the link names, so the renames below come after them. */
#include "dk_fw_mem.h"
#include "dk_fw_string.h"
#include "dk_fw_window.h"
#include "../../../src/fw_block.h"

#define dk_fw_mem_free dw_mem_free
#define dk_fw_string_std_string_ctor dw_string_ctor
#define dk_fw_string_std_string_dtor dw_string_dtor
#define dk_fw_window_confirm_ctor dw_confirm_ctor
#define dk_fw_window_multichoice_ctor dw_multichoice_ctor
#define dk_fw_window_message_ctor dw_message_ctor
#define dk_fw_window_toast dw_toast
#define dk_fw_window_ui_states dw_ui_states
#define fw_confirm_cb_vt dw_confirm_vt
#define fw_choice_cb_vt dw_choice_vt
#define fw_message_cb_vt dw_message_vt

static int opened; /* blocks asked for and views pushed */

uint8_t *dw_new_block(uint32_t obj_bytes, const uint8_t *cb_vt)
{
    opened++;
    return 0;
}
uint8_t *dw_fw_new(uint32_t n)
{
    opened++;
    return 0;
}
int dw_push_shared(uint8_t *blk)
{
    opened++;
    return 0;
}
int dw_poll_start(void)
{
    return 0;
}
uint32_t dw_fn_manager(uint32_t *dest, const uint32_t *src, uint32_t op)
{
    return 0;
}
static void dw_mem_free(uint8_t *p)
{
}
static void dw_string_ctor(uint32_t *s, const char *cstr, const uint8_t *alloc)
{
}
static void dw_string_dtor(uint32_t *s)
{
}
static void dw_confirm_ctor(uint8_t *self, const uint32_t *title, const uint32_t *text,
                            const std_function *cb, uint8_t flag)
{
}
static void dw_multichoice_ctor(uint8_t *self, const uint32_t *items, const uint32_t *title,
                                const std_function *cb, uint8_t vertical)
{
}
static void dw_message_ctor(uint8_t *self, const uint32_t *line1, const uint32_t *line2)
{
}
static void dw_toast(uint8_t *states, const char *fmt, ...)
{
}
static uint8_t *dw_ui_states(void)
{
    return 0;
}
static const uint8_t dw_confirm_vt, dw_choice_vt, dw_message_vt;

#include "../../../src/dialog_windows.c"

/* ---- the test's side ---- */

uint32_t rt_source(void);

static int confirms, choices;
static int32_t confirm_answer;
static uint32_t confirm_source;

static void confirmed(void *arg, int32_t answer)
{
    confirms++;
    confirm_answer = answer;
    confirm_source = rt_source();
}
static void chosen(void *arg, int32_t item)
{
    choices++;
}

/* A dialog of `holder` is open; nothing is queued and `asker` has no refusal told yet. */
void dw_reset(uintptr_t holder, uintptr_t asker)
{
    memset(&g_dialog, 0, sizeof g_dialog);
    memset(&g_queue, 0, sizeof g_queue);
    memset(&g_answers, 0, sizeof g_answers);
    opened = confirms = choices = 0;
    confirm_answer = -1;
    confirm_source = 0;
    ui_open_refused_drop_owner(asker);
    ui_dialog_begin(&g_dialog, 1, holder, 0, 0);
}
int32_t dw_confirm(uintptr_t asker)
{
    return dk_ui_confirm((dk_ui *)asker, "DELETE", "SURE?", confirmed, 0);
}
int32_t dw_choice(uintptr_t asker)
{
    static const char *const items[] = {"ONE", "TWO"};
    return dk_ui_choice_at((dk_ui *)asker, "PICK", items, 2, 0, chosen, 0);
}
void dw_pass(void)
{
    ui_dialog_windows_pass();
}
int dw_opened(void)
{
    return opened;
}
int dw_confirms(void)
{
    return confirms;
}
int dw_choices(void)
{
    return choices;
}
int32_t dw_confirm_answer(void)
{
    return confirm_answer;
}
uint32_t dw_confirm_source(void)
{
    return confirm_source;
}
