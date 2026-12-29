/**
 * @file dk/core/key_names.h
 *
 * The name of each key as the user reads it on a device. All texts about keys use this one table.
 */
#ifndef DK_CORE_KEY_NAMES_H
#define DK_CORE_KEY_NAMES_H
/* For maintainers: hand-written. Where a device prints another name, dk_key_label (generated from devices/<device>.toml) has it. */
#include <dk/shared/key_labels.h>
#include <dk/shared/keys.h>

/** The longest text of `dk_key_names_press` and its NUL. */
enum { DK_KEY_NAMES_PRESS_BYTES = 24 };

/**
 * Returns the name of a key on a device.
 * @param device the device number, from `dk_module_ctx_device`
 * @param key a `DK_KEY_*` value
 * @return the name; "" for `DK_KEY_NONE`; "?" for a value that is no key
 */
static inline const char *dk_key_name(uint32_t device, uint32_t key)
{
    /* by key number (sdk/decl/keys.toml), as most panels print them */
    static const char *const names[] = {
        "",         "TRIG",       "SRC",      "FLTR",    "AMP",     "FX",      "MOD",     "PRESET",
        "SETTINGS", "TEMPO",      "YES",      "UP",      "NO",      "LEFT",    "DOWN",    "RIGHT",
        "TRK",      "FUNC",       "KEYBOARD", "RECORD",  "PLAY",    "STOP",    "PAGE",    "PTN",
        "SONG",     "TRIG 1",     "TRIG 2",   "TRIG 3",  "TRIG 4",  "TRIG 5",  "TRIG 6",  "TRIG 7",
        "TRIG 8",   "TRIG 9",     "TRIG 10",  "TRIG 11", "TRIG 12", "TRIG 13", "TRIG 14", "TRIG 15",
        "TRIG 16",  "ENC1",       "ENC2",     "ENC3",    "ENC4",    "ENC5",    "ENC6",    "ENC7",
        "ENC8",     "LEVEL PUSH",
    };
    _Static_assert(sizeof names / sizeof names[0] == DK_KEY_LEVEL_PUSH + 1,
                   "one name for each key");
    const char *printed = dk_key_label(device, key);
    if (printed)
        return printed;
    return key < sizeof names / sizeof names[0] ? names[key] : "?";
}

/**
 * Writes the text of the keys that the user presses: one name, or a range such as TRIG 1-16.
 * @param out receives the text and its NUL, `DK_KEY_NAMES_PRESS_BYTES` bytes
 * @param device the device number, from `dk_module_ctx_device`
 * @param press the first key, a `DK_KEY_*` value
 * @param count the number of consecutive keys from `press`; 0 writes an empty text
 * @return the number of characters
 */
static inline uint32_t dk_key_names_press(char out[DK_KEY_NAMES_PRESS_BYTES], uint32_t device,
                                          uint32_t press, uint32_t count)
{
    uint32_t n = 0;
    const char *first = count ? dk_key_name(device, press) : "";
    while (*first && n < DK_KEY_NAMES_PRESS_BYTES - 1)
        out[n++] = *first++;
    if (count > 1) {
        /* numbered keys of one stem read as TRIG 1-16; others as A-B */
        const char *from = dk_key_name(device, press);
        const char *last = dk_key_name(device, press + count - 1);
        uint32_t length = 0, stem, same = 0;
        while (from[length])
            length++;
        stem = length;
        while (stem && from[stem - 1] >= '0' && from[stem - 1] <= '9')
            stem--;
        while (same < stem && from[same] == last[same])
            same++;
        if (stem < length && same == stem && last[stem])
            last += stem;
        if (n < DK_KEY_NAMES_PRESS_BYTES - 1)
            out[n++] = '-';
        while (*last && n < DK_KEY_NAMES_PRESS_BYTES - 1)
            out[n++] = *last++;
    }
    out[n] = 0;
    return n;
}

#endif
