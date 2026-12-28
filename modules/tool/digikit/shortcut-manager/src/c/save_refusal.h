/* save_refusal: why a change of keys was not saved, by the status of dk_bindings_rebind and dk_bindings_reset: the one rule for the page on the device and the Workbench
 * queries. The numbers are those of the enum `Refusal` of workbench/shortcuts.proto, which shortcut_queries.c checks. No firmware call. */
#ifndef SHORTCUT_SAVE_REFUSAL_H
#define SHORTCUT_SAVE_REFUSAL_H
#include <stdint.h>

enum {
    SAVE_REFUSAL_NONE = 0,
    SAVE_REFUSAL_NO_PROJECT = 1,
    SAVE_REFUSAL_NO_ROOM = 2,
    SAVE_REFUSAL_MODULE_GONE = 3,
    SAVE_REFUSAL_UPDATE_DIGIKIT = 4,
    SAVE_REFUSAL_SHORTCUTS_FULL = 5,
    SAVE_REFUSAL_CARD_ERROR = 6,
    SAVE_REFUSAL_TRY_AGAIN = 7,
    SAVE_REFUSAL_NOT_IN_THIS_PROJECT =
        8, /* every project has the new keys, this one keeps its own */
    SAVE_REFUSAL_WRONG_KEYS =
        9, /* not keys of this action: one key for a group, a group for one key, no key */
    SAVE_REFUSAL_SAME_KEY = 10 /* not of a status: dk_shortcuts_check says it */
};

/* The reason of a negative status; SAVE_REFUSAL_TRY_AGAIN for one with no reason of its own. */
uint32_t save_refusal(int32_t status);

#endif
