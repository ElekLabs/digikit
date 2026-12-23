#include <dk/chooser/logic.h>
#include <dk/core/path.h>
#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/sample/pool.h>

static char lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c;
}

int dk_chooser_row_before(const dk_chooser_row *a, const dk_chooser_row *b)
{
    int i;
    if (a->dir != b->dir)
        return a->dir > b->dir;
    for (i = 0; a->name[i] || b->name[i]; i++) {
        char x = lower(a->name[i]), y = lower(b->name[i]);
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
        if (!dk_chooser_row_before(r, &rows[idx[cap - 1]]))
            return 0;
        slot = idx[cap - 1];
    }
    for (i = 0; i < DK_CHOOSER_NAME; i++)
        rows[slot].name[i] = r->name[i];
    rows[slot].size = r->size;
    rows[slot].dir = r->dir;
    /* idx[*n - 1] is the hole: the new row's place or the dropped row's */
    for (j = *n - 1; j > 0 && dk_chooser_row_before(&rows[slot], &rows[idx[j - 1]]); j--)
        idx[j] = idx[j - 1];
    idx[j] = (uint8_t)slot;
    return 1;
}

int dk_chooser_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap)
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

int dk_sample_pool_selectable(int status)
{
    return status == DK_SAMPLE_QUEUED || status == DK_SAMPLE_LOADING || status == DK_SAMPLE_READY;
}

int dk_sample_pool_replaceable(int status)
{
    return status != DK_SAMPLE_UNUSED;
}

typedef struct err_text {
    int code;
    const char *tail, *info;
} err_text;

static const err_text errs[] = {
    {DK_SAMPLE_E_NOT_FOUND, "!MISSING", "FILE NOT FOUND"},
    {DK_SAMPLE_E_READ, "!READ ERROR", "CARD READ FAILED"},
    {DK_SAMPLE_E_FORMAT, "!BAD FORMAT", "NEEDS PCM16 48K WAV"},
    {DK_SAMPLE_E_TOO_BIG, "!TOO BIG", "DOES NOT FIT THE POOL"},
    {DK_SAMPLE_E_LOST, "!LOST", "LOST, RELOAD FAILED"},
    {DK_SAMPLE_E_POOL, "!POOL FULL", "POOL FULL: CLEAR ONE"},
    {DK_SAMPLE_E_CHANGED, "!CHANGED", "FILE HAS CHANGED"},
    {DK_SAMPLE_E_SEL_PATH, "!BAD PATH", "PATH TOO LONG OR BAD"},
    {DK_SAMPLE_E_CONTRACT, "NO SAMPLE POOL", "NO SAMPLE POOL"},
    {DK_E_PEER_NOT_READY, "!NO PEER", "PEER NOT READY"},
};

static void err_other(char *out, int code)
{
    uint32_t n = dk_text_append(out, 32, 0, "ERR -");
    dk_text_utoa(out + n, (uint32_t)(code < 0 ? -code : code));
}

void dk_sample_pool_err_tail(char *out, int code)
{
    unsigned i;
    out[0] = 0;
    for (i = 0; i < sizeof errs / sizeof errs[0]; i++)
        if (errs[i].code == code) {
            dk_text_append(out, 20, 0, errs[i].tail);
            return;
        }
    dk_text_append(out, 20, 0, "!");
    err_other(out + 1, code);
}

void dk_sample_pool_err_info(char *out, int code)
{
    unsigned i;
    out[0] = 0;
    for (i = 0; i < sizeof errs / sizeof errs[0]; i++)
        if (errs[i].code == code) {
            dk_text_append(out, 32, 0, errs[i].info);
            return;
        }
    err_other(out, code);
}

/* The pool keeps PCM16 planar, 2 bytes to a mono frame, so the free run in bytes is twice its frames; a file of the pool's formats is about its PCM in size. */
void dk_sample_pool_fail_text(char *out, int code, uint32_t need_bytes, int32_t free_frames)
{
    char size[8];
    uint32_t n;
    if (code != DK_SAMPLE_E_TOO_BIG || need_bytes == 0) {
        dk_sample_pool_err_info(out, code);
        return;
    }
    dk_text_size(size, need_bytes);
    n = dk_text_append(out, 32, 0, "NEED ");
    n = dk_text_append(out, 32, n, size);
    if (free_frames < 0)
        return;
    dk_text_size(size, (uint32_t)free_frames * 2u);
    n = dk_text_append(out, 32, n, " MAX ");
    dk_text_append(out, 32, n, size);
}

static void cell_copy(char *to, uint32_t cap, const char *from)
{
    uint32_t i = 0;
    while (from && from[i] && i + 1 < cap) {
        to[i] = from[i];
        i++;
    }
    to[i] = 0;
}

void dk_sample_pool_cell(dk_chooser_cell *out, int32_t index, int32_t current,
                         const dk_sample_pool_state *state)
{
    int32_t status = state->status;
    char secs[8];
    uint32_t tn = 0;
    out->left[0] = (char)('0' + index / 10 % 10);
    out->left[1] = (char)('0' + index % 10);
    out->left[2] = current ? '>' : 0;
    out->left[3] = 0;
    out->name[0] = 0;
    out->right[0] = 0;
    out->mark = DK_CHOOSER_MARK_NONE;
    out->current = current ? 1 : 0;
    if (status == DK_SAMPLE_UNUSED) {
        cell_copy(out->name, sizeof out->name, "-");
        return;
    }
    cell_copy(out->name, sizeof out->name, state->name);
    if (status < 0) {
        char tail[20];
        dk_sample_pool_err_tail(tail, status);
        cell_copy(out->right, sizeof out->right, tail);
        out->mark = DK_CHOOSER_MARK_ERROR;
    } else if (status == DK_SAMPLE_QUEUED) {
        cell_copy(out->right, sizeof out->right, "QUEUED");
        out->mark = DK_CHOOSER_MARK_LOADING;
    } else if (status == DK_SAMPLE_LOADING) {
        cell_copy(out->right, sizeof out->right, "LOADING...");
        out->mark = DK_CHOOSER_MARK_LOADING;
    } else if (status == DK_SAMPLE_READY) {
        dk_text_secs(secs, state->frames, state->rate);
        tn = dk_text_append(out->right, sizeof out->right, tn, state->channels == 2 ? "S " : "M ");
        dk_text_append(out->right, sizeof out->right, tn, secs);
    }
}
