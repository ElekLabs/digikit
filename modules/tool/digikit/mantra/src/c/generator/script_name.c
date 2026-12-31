/* script_name: see script_name.h. */
#include "script_name.h"

#include <dk/core/text.h>
#include <stdint.h>

static int is_name_char(char c)
{
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == ' ' ||
           c == '-' || c == '_';
}

script_file script_name_of_file(const char *file, char name[SAVED_SCRIPT_NAME_MAX + 1u])
{
    const uint32_t len = dk_text_len(file);
    const uint32_t suffix = sizeof SAVED_SCRIPT_SUFFIX - 1u;
    if (len < suffix || !dk_text_equal(file + len - suffix, SAVED_SCRIPT_SUFFIX))
        return SCRIPT_FILE_OTHER;
    const uint32_t stem = len - suffix;
    if (!stem || stem > SAVED_SCRIPT_NAME_MAX)
        return SCRIPT_FILE_BAD_NAME;
    for (uint32_t i = 0; i < stem; ++i) {
        if (!is_name_char(file[i]))
            return SCRIPT_FILE_BAD_NAME;
        name[i] = file[i];
    }
    name[stem] = 0;
    return SCRIPT_FILE_NAMED;
}

int script_name_order(const char *a, const char *b)
{
    while (*a && *a == *b) {
        ++a;
        ++b;
    }
    return (uint8_t)*a - (uint8_t)*b;
}

static char lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c - 'A' + 'a') : c;
}

int script_name_clashes(const char *a, const char *b)
{
    while (*a && lower(*a) == lower(*b)) {
        ++a;
        ++b;
    }
    return lower(*a) == lower(*b);
}
