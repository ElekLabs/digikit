/**
 * @file dk/platform/menu_exit.h
 *
 * A menu exit closes the menus over the parameter page, so that the user is back on that page.
 *
 * Use it from a screen that was opened from the SETTINGS menu, when your module goes on over the parameter page. The firmware has no call for this: the exit taps
 * SETTINGS, which closes the SETTINGS menu and its views. FUNC + SETTINGS saves the project, so with FUNC down it does nothing and the menus stay. It taps one time.
 *
 *   dk_menu_exit_init(&m, input, device);          // in init; `input` from dk_input_open, or NULL
 *   dk_menu_exit_reset(&m);                        // when your screen opens
 *   const int takes = dk_menu_exit_see(&m, e);     // for each event of the screen: take the key when `takes` is not 0
 *   dk_menu_exit_run(&m);                          // after you close your screen
 *
 * Limits: a module that calls it needs core/input; without it the menus stay. */
#ifndef DK_PLATFORM_MENU_EXIT_H
#define DK_PLATFORM_MENU_EXIT_H
#include <dk/input/gen/imports.h>
#include <dk/platform/input.h>
#include <dk/platform/input_event.h>
#include <dk/shared/key_labels.h>
#include <dk/shared/keys.h>

/** The state of one screen. */
typedef struct dk_menu_exit {
    dk_input *input; /**< NULL without core/input */
    uint32_t device; /**< the device of the module */
    uint8_t func;    /**< not 0: FUNC is down, as the events of the screen say */
} dk_menu_exit;

/**
 * Sets the exit up.
 * @param m the exit; not NULL
 * @param input the handle from `dk_input_open`, or NULL
 * @param device `dk_module_ctx_device` of your module
 */
static inline void dk_menu_exit_init(dk_menu_exit *m, dk_input *input, uint32_t device)
{
    m->input = input;
    m->device = device;
    m->func = 0;
}

/**
 * Starts a new screen: FUNC is up until an event says different.
 * @param m the exit; not NULL
 */
static inline void dk_menu_exit_reset(dk_menu_exit *m)
{
    m->func = 0;
}

/**
 * Reads one event of the screen.
 * @param m the exit; not NULL
 * @param e the event; not NULL
 * @return 1 when the screen must take the key: it takes the press of FUNC, so that it also gets the release
 */
static inline int dk_menu_exit_see(dk_menu_exit *m, const dk_input_event *e)
{
    const int is_func = e->kind == DK_INPUT_KEY && e->control == DK_KEY_FUNC;
    if (is_func)
        m->func = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    else
        m->func = (e->flags & DK_INPUT_FLAG_FUNC) != 0;
    return is_func;
}

/**
 * Taps SETTINGS, unless FUNC is down.
 * @param m the exit; not NULL
 */
static inline void dk_menu_exit_run(const dk_menu_exit *m)
{
    const uint32_t key = dk_key_code(m->device, DK_KEY_SETTINGS);
    if (!m->input || !key || m->func)
        return;
    dk_input_key(m->input, key, 1);
    dk_input_key(m->input, key, 0);
}

#endif
