/* What the host drivers put in place of the device: the shortcuts service and the binding list over made-up data (fake_service.c) and the list of a focus (sdk/tests/host/fake_focus.c). */
#ifndef SHORTCUT_FAKE_H
#define SHORTCUT_FAKE_H
#include <dk/platform/bindings.h>

#include "../src/c/shortcut_page.h"

typedef struct fake_action {
    const char *module, *label;
    uint16_t hold, press, default_hold, default_press;
    uint8_t press_count, default_count, page_only, dropped, in_project, gone;
} fake_action;

typedef struct fake_service {
    fake_action action[DK_MAX_SHORTCUT_ACTIONS];
    uint32_t count, revision, stores;
    int armed, captured;
    uint16_t captured_hold, captured_press;
    int refuse_capture, refuse_list, refuse_confirm, cancel_key;
    /* What a device's firmware does on keys (1 and the name, or 0 when free), or NULL: the made-up device of this fake. */
    int (*stock)(uint32_t hold, uint32_t press, uint32_t count, char *name, uint32_t max);
    char stock_name[16];   /* the name `stock` gave last */
    int32_t refuse_change; /* the status that rebind and reset give, or 0 */
    /* what the page asked */
    int captures, cancels, rebinds, resets, confirms, lists;
    uint32_t scope, saved_module, saved_action, opening;
    uint8_t source[4];
    char title[32];
} fake_service;

extern fake_service fake;
extern const shortcut_effects fake_effects;

/* Three modules and eleven actions: clashes (one with an action of one page), one action of one page, one stock combination in use. What the device does there is made up. */
void fake_sample(void);
void fake_empty(void);
void fake_add(const char *module, const char *label, uint32_t hold, uint32_t press, uint32_t count,
              int page_only);
/* What a device test's card shows: the fixture test/shortcut-demo (by its name) with its three actions and default keys, on a device that does `stock` with its keys. */
void fake_fixture(int (*stock)(uint32_t, uint32_t, uint32_t, char *, uint32_t));
/* The user completes a chord: it is taken only while the service records. */
void fake_chord(uint32_t hold, uint32_t press);
/* The module is unloaded: its actions leave the list. */
void fake_remove(const char *module);

#endif
