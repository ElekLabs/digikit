/* edit_view: see edit_view.h. */
#include "edit_view.h"

#include <dk/platform/shortcuts.h>
#include <dk/shared/keys.h>
#include <dk/shortcuts/gen/imports.h>

#include "../line/header_view.h"

static edit_session session;

static void yes_on(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    edit_session_yes_down(&session);
}

static void yes_off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    edit_session_yes_up(&session);
}

static void no_off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    edit_session_no_up(&session);
}

static const dk_mode_key keys[] = {
    {.size = sizeof(dk_mode_key), .key = DK_KEY_YES, .on = yes_on, .off = yes_off},
    {.size = sizeof(dk_mode_key), .key = DK_KEY_NO, .off = no_off},
};

static int32_t keys_take(void)
{
    return dk_shortcuts_mode_begin(keys, sizeof keys / sizeof keys[0], 0);
}

static void keys_give(void)
{
    dk_shortcuts_mode_end();
}

static const edit_session_ports ports = {keys_take, keys_give, header_view_note};

static int source(header_line *out)
{
    return edit_session_pass(&session, out);
}

void edit_view_init(const snapshots_calls *calls)
{
    edit_session_init(&session, calls, &ports);
}

int32_t edit_view_begin(uint8_t slot)
{
    const int32_t r = edit_session_begin(&session, slot);
    if (r == 0)
        header_view_follow(source);
    return r;
}

edit_session *edit_view_session(void)
{
    return &session;
}

void edit_view_fini(void)
{
    edit_session_drop(&session);
}
