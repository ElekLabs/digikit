/* The menu's dialogs, and the record of the last one that the device tests read (say.h). */
#include <stdint.h>
#include <dk/platform/ui.h>
#include <dk_ui_core.h>
#include "dkrt.h"
#include "menu.h"
#include "result_words.h"
#include "say.h"
#include "text_builder.h"

/* The last dialog the menu opened: title, text and how many were opened. */
uint8_t DK_POPUP[48];
uint8_t DK_POPUP_TEXT[48];
uint32_t DK_POPUPS;

/* A question (a confirm) that cannot open because another dialog is open waits and opens on a later UI pass (say_poll), instead of being dropped. One waits at most. A message
   (no question) goes to dk_ui_message, which waits in core/ui itself. */
#define SAY_PASSES 3000
static char g_say_title[48], g_say_text[48];
static dk_ui_confirm_fn *g_say_done;
static uint8_t g_say_pending;
static uint32_t g_say_wait;

static void say_poll(void);

/* What the last dialog said, for the device tests (DK_POPUP). */
static void say_record(const char *title, const char *text)
{
    copy_text(DK_POPUP, sizeof DK_POPUP, title);
    copy_text(DK_POPUP_TEXT, sizeof DK_POPUP_TEXT, text);
    DK_POPUPS++;
}

static void say_try(void)
{
    if (dk_ui_confirm(menu_ui(), g_say_title, g_say_text, g_say_done, 0) == 0) {
        say_record(g_say_title, g_say_text);
        g_say_pending = 0;
    }
}

static void say_poll(void)
{
    if (g_say_pending && ++g_say_wait < SAY_PASSES)
        say_try();
    if (!g_say_pending || g_say_wait >= SAY_PASSES) {
        g_say_pending = 0;
        dkrt_poll_remove((uintptr_t)say_poll);
    }
}

/* Says `title` and `text`: a message the user dismisses when `done` is 0, a question whose answer goes to `done` otherwise. */
void say(const char *title, const char *text, dk_ui_confirm_fn *done)
{
    if (!done) {
        if (dk_ui_message(menu_ui(), title, text) == 0)
            say_record(title, text);
        return;
    }
    copy_text((uint8_t *)g_say_title, sizeof g_say_title, title);
    copy_text((uint8_t *)g_say_text, sizeof g_say_text, text);
    g_say_done = done;
    g_say_pending = 1;
    g_say_wait = 0;
    say_try();
    if (g_say_pending && dkrt_poll_add((uintptr_t)say_poll) != DKRT_OK)
        g_say_pending = 0;
}

void fail_text(const char *what, int32_t code)
{
    txt t;
    t_init(&t);
    status_text(&t, code);
    say(what, t.b, 0);
}
