/* core/ui-components: the rules of the sample chooser's rows (<dk/chooser/logic.h>): sort, find, and whether a folder is gone. Pure functions, no state. Linked into the
   system package and compiled by the host tests; see param_row.c. */
#include <dk/chooser/logic.h>
#include <dk/core/status.h>

static char row_sort_lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c;
}

/* Folders come first, then names without regard to case, then the bytes of the names, so the order is total: 1 when `a` sorts before `b`. */
static int row_before(const dk_chooser_row *a, const dk_chooser_row *b)
{
    int i;
    if (a->dir != b->dir)
        return a->dir > b->dir;
    for (i = 0; a->name[i] || b->name[i]; i++) {
        char x = row_sort_lower(a->name[i]), y = row_sort_lower(b->name[i]);
        if (x != y)
            return (uint8_t)x < (uint8_t)y;
    }
    for (i = 0; a->name[i] || b->name[i]; i++)
        if (a->name[i] != b->name[i])
            return (uint8_t)a->name[i] < (uint8_t)b->name[i];
    return 0;
}

int dk_chooser_row_insert(dk_chooser_row *rows, uint8_t *idx, int *n, int cap,
                          const dk_chooser_row *r)
{
    int slot, j, i;
    if (*n < cap)
        slot = (*n)++;
    else {
        if (!row_before(r, &rows[idx[cap - 1]]))
            return 0;
        slot = idx[cap - 1];
    }
    for (i = 0; i < DK_CHOOSER_NAME; i++)
        rows[slot].name[i] = r->name[i];
    rows[slot].size = r->size;
    rows[slot].dir = r->dir;
    /* idx[*n - 1] is the hole: the new row's place or the dropped row's */
    for (j = *n - 1; j > 0 && row_before(&rows[slot], &rows[idx[j - 1]]); j--)
        idx[j] = idx[j - 1];
    idx[j] = (uint8_t)slot;
    return 1;
}

int dk_chooser_row_find(const dk_chooser_row *rows, const uint8_t *idx, int n, const char *name)
{
    int at, i;
    if (!name[0])
        return -1;
    for (at = 0; at < n; at++) {
        const dk_chooser_row *r = &rows[idx[at]];
        if (r->dir)
            continue;
        for (i = 0; r->name[i] == name[i]; i++)
            if (!name[i])
                return at;
    }
    return -1;
}

int dk_chooser_dir_gone(int code)
{
    return code == DK_E_NOT_FOUND;
}
