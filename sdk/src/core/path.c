/* The two path helpers of <dk/core/path.h> that only the chooser needs: a module that calls one links it. The others are the system package's. */
#include <dk/core/path.h>
#include <dk/core/text.h>

int dk_path_parent(char *dir)
{
    uint32_t n = dk_text_len(dir);
    if (n == 0)
        return 0;
    while (n > 0 && dir[n - 1] != '/')
        n--;
    dir[n > 0 ? n - 1 : 0] = 0;
    return 1;
}

int dk_path_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap)
{
    const char *l = dk_path_leaf(path);
    uint32_t n = dk_text_len(path), ln = dk_text_len(l), dn = n - ln, i;
    if (!n)
        return 0;
    if (dn)
        dn--; /* the '/' between */
    if (dn + 1 > dir_cap)
        return 0;
    for (i = 0; i < dn; i++)
        dir[i] = path[i];
    dir[dn] = 0;
    if (ln + 1 > leaf_cap)
        ln = 0;
    for (i = 0; i < ln; i++)
        leaf[i] = l[i];
    leaf[ln] = 0;
    return 1;
}
