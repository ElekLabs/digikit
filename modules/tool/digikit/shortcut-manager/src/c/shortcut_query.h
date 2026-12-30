/* shortcut_query: the mapping of the shortcut calls to the fields of the Workbench queries (workbench/shortcuts.proto): text fields, and the keys and key groups of this
 * device. Pure logic: the check of the service is the `probe` that the caller passes in, so a host driver can run it. */
#ifndef SHORTCUT_QUERY_H
#define SHORTCUT_QUERY_H
#include <dk/platform/shortcuts.h>

/* dk_shortcuts_check for no action: 0 and `out`, or a negative status. */
typedef int32_t (*shortcut_probe)(uint32_t hold, uint32_t press, dk_shortcut_check *out);

typedef struct shortcut_key {
    uint32_t code;         /* a DK_KEY_* or DK_KEYGROUP_* value */
    uint32_t first, count; /* the keys that `code` stands for */
    uint8_t hold, press;   /* what the user can do with it */
} shortcut_key;

/* Copies the text of the `size` bytes at `in` (ended by NUL, or full) into the `capacity` bytes at `out`, cut to fit and ended by NUL. Returns its length. */
uint32_t shortcut_query_text(char *out, uint32_t capacity, const char *in, uint32_t size);

/* The keys of this device from the `first`th on, at most `max`: the single keys, then the key groups with keys that no earlier group has. `next` is the `first` of the
 * next page, 0 when there is none. Returns the number written. */
uint32_t shortcut_query_keys(shortcut_probe probe, uint32_t first, shortcut_key *out, uint32_t max,
                             uint32_t *next);

/* The code that stands for `count` keys from `press`: the key itself for one key, else the key group of the device that has them; 0 when there is none. */
uint32_t shortcut_query_code(shortcut_probe probe, uint32_t press, uint32_t count);

#endif
