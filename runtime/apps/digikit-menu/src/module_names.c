/* A module's names: cut for a title, and matched against the boot's names (module_names.h). */
#include <stdint.h>
#include "capitals.h"
#include "module_names.h"

static char lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c;
}

/* The file name of a path, upper case, at most max characters: from the end, or with head the first ones. */
void name_of(const uint8_t *p, int len, int max, int head, txt *t)
{
    int start = 0;
    for (int k = 0; k < len; k++)
        if (p[k] == '/')
            start = k + 1;
    int n = len - start;
    if (n > max) {
        if (!head)
            start += n - max;
        n = max;
    }
    for (int k = 0; k < n; k++)
        t_c(t, upper((char)p[start + k]));
}

int path_len(const uint8_t *p, int max)
{
    int n = 0;
    while (n < max && p[n])
        n++;
    return n;
}

int stem_len(const uint8_t *p)
{
    int l = path_len(p, 63);
    if (l > 4 && p[l - 4] == '.' && lower((char)p[l - 3]) == 'd' && lower((char)p[l - 2]) == 'k' &&
        lower((char)p[l - 1]) == 'm')
        l -= 4;
    return l;
}

/* Short titles keep both ends of the module name. */
void short_name(const uint8_t *name, int len, int max, txt *t)
{
    txt full;
    t_init(&full);
    for (int k = 0; k < len && k < 63; k++) /* a `/` in a header name is part of it */
        t_c(&full, upper((char)name[k]));
    if (full.n <= max) {
        t_s(t, full.b);
        return;
    }
    int tail = max / 2 - 1, head = max - 1 - tail;
    for (int k = 0; k < head; k++)
        t_c(t, full.b[k]);
    t_c(t, '~');
    t_s(t, full.b + full.n - tail);
}

/* Is the file name `name` (a boot name: the leaf of a store path, 27 characters at most, NUL padded) the leaf of the path p? */
int leaf_is(const uint8_t *p, const uint8_t *name)
{
    int start = 0;
    for (int k = 0; k < 63 && p[k]; k++)
        if (p[k] == '/')
            start = k + 1;
    for (int c = 0; c < BOOT_NAME_LEN - 1; c++) {
        if (p[start + c] != name[c])
            return 0;
        if (!name[c])
            return 1;
    }
    return 1;
}

int same_text(const uint8_t *a, const uint8_t *b, int max)
{
    for (int i = 0; i < max; i++) {
        if (a[i] != b[i])
            return 0;
        if (!a[i])
            return 1;
    }
    return 1;
}
