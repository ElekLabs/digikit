/* menu_exit: see menu_exit.h. */
#include "menu_exit.h"

#include <dk/input/gen/imports.h>
#include <dk/shared/key_labels.h>
#include <dk/shared/keys.h>

void menu_exit_init(menu_exit *m, dk_input *input, uint32_t device)
{
    m->input = input;
    m->device = device;
    m->func = 0;
}

void menu_exit_reset(menu_exit *m)
{
    m->func = 0;
}

int menu_exit_see(menu_exit *m, const dk_input_event *e)
{
    const int is_func = e->kind == DK_INPUT_KEY && e->control == DK_KEY_FUNC;
    if (is_func)
        m->func = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    else
        m->func = (e->flags & DK_INPUT_FLAG_FUNC) != 0;
    return is_func;
}

void menu_exit_run(const menu_exit *m)
{
    const uint32_t key = dk_key_code(m->device, DK_KEY_SETTINGS);
    if (!m->input || !key || m->func)
        return;
    dk_input_key(m->input, key, 1);
    dk_input_key(m->input, key, 0);
}
