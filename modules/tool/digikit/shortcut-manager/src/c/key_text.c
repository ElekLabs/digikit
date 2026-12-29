/* key_text: see key_text.h. */
#include "key_text.h"

#include <dk/shared/key_labels.h>

/* The logical keys by key number (sdk/decl/keys.toml; 0 is no key), as most panels print them: where a device prints another name, dk_key_label has it. */
static const char *const names[] = {
    "",         "TRIG",       "SRC",      "FLTR",    "AMP",     "FX",      "MOD",     "PRESET",
    "SETTINGS", "TEMPO",      "YES",      "UP",      "NO",      "LEFT",    "DOWN",    "RIGHT",
    "TRK",      "FUNC",       "KEYBOARD", "RECORD",  "PLAY",    "STOP",    "PAGE",    "PTN",
    "SONG",     "TRIG 1",     "TRIG 2",   "TRIG 3",  "TRIG 4",  "TRIG 5",  "TRIG 6",  "TRIG 7",
    "TRIG 8",   "TRIG 9",     "TRIG 10",  "TRIG 11", "TRIG 12", "TRIG 13", "TRIG 14", "TRIG 15",
    "TRIG 16",  "ENC1",       "ENC2",     "ENC3",    "ENC4",    "ENC5",    "ENC6",    "ENC7",
    "ENC8",     "LEVEL PUSH",
};
_Static_assert(sizeof names / sizeof names[0] == DK_KEY_LEVEL_PUSH + 1, "one name for each key");

static const char *name_of(uint32_t device, uint32_t key)
{
    const char *printed = dk_key_label(device, key);
    if (printed)
        return printed;
    return key < sizeof names / sizeof names[0] ? names[key] : "?";
}

static int is_digit(char c)
{
    return c >= '0' && c <= '9';
}

/* The number at the end of `last` when `last` is the stem of `first` and a number (TRIG1 and TRIG16 give 16), else 0. */
static const char *run_number(const char *first, const char *last)
{
    uint32_t stem = 0;
    while (first[stem])
        stem++;
    const uint32_t length = stem;
    while (stem && is_digit(first[stem - 1]))
        stem--;
    if (stem == length)
        return 0;
    for (uint32_t i = 0; i < stem; i++)
        if (first[i] != last[i])
            return 0;
    return last[stem] ? last + stem : 0;
}

void key_text_add(line_text *t, uint32_t device, uint32_t hold, uint32_t press, uint32_t count)
{
    if (hold) {
        line_text_add(t, name_of(device, hold));
        line_text_add(t, "+");
    }
    const char *first = name_of(device, press);
    line_text_add(t, first);
    if (count <= 1)
        return;
    /* consecutive numbered keys read as TRIG 1-16; others as A-B */
    const char *last = name_of(device, press + count - 1);
    const char *number = run_number(first, last);
    line_text_add(t, "-");
    line_text_add(t, number ? number : last);
}
