/* core/ui-components: the texts of the sample chooser and the sample picker (<dk/chooser/logic.h>): the pool row, the error texts, and the INFO lines of a slot and of a file. Pure functions
   of values the module passes in: no state, no callbacks, no service calls. Linked into the system package and compiled by the host tests; see param_row.c. */
#include "ui_components.h"
#include <dk/chooser/logic.h>
#include <dk/core/path.h>
#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/sample/pool.h>

int dk_sample_slot_selectable(int status)
{
    return status == DK_SAMPLE_QUEUED || status == DK_SAMPLE_LOADING || status == DK_SAMPLE_READY;
}

int dk_sample_slot_replaceable(int status)
{
    return status != DK_SAMPLE_UNUSED;
}

typedef struct sample_err {
    int code;
    const char *tail, *info;
} sample_err;

static const sample_err sample_errs[] = {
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

static void sample_err_other(char *out, int code)
{
    uint32_t n = dk_text_append(out, 32, 0, "ERR -");
    dk_text_utoa(out + n, (uint32_t)(code < 0 ? -code : code));
}

/* The tail of a row for an error code; `out` holds 20 bytes and the text is 14 characters at most. */
static void err_tail(char *out, int code)
{
    unsigned i;
    out[0] = 0;
    for (i = 0; i < sizeof sample_errs / sizeof sample_errs[0]; i++)
        if (sample_errs[i].code == code) {
            dk_text_append(out, 20, 0, sample_errs[i].tail);
            return;
        }
    dk_text_append(out, 20, 0, "!");
    sample_err_other(out + 1, code);
}

void dk_sample_slot_err_info(char *out, int code)
{
    unsigned i;
    out[0] = 0;
    for (i = 0; i < sizeof sample_errs / sizeof sample_errs[0]; i++)
        if (sample_errs[i].code == code) {
            dk_text_append(out, 32, 0, sample_errs[i].info);
            return;
        }
    sample_err_other(out, code);
}

/* The pool keeps PCM16 planar, 2 bytes to a mono frame, so the free run in bytes is twice its frames; a file of the pool's formats is about its PCM in size. */
void dk_sample_slot_fail_text(char *out, int code, uint32_t need_bytes, int32_t free_frames)
{
    char size[8];
    uint32_t n;
    if (code != DK_SAMPLE_E_TOO_BIG || need_bytes == 0) {
        dk_sample_slot_err_info(out, code);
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

void dk_sample_slot_cell(dk_chooser_cell *out, int32_t index, int32_t current,
                         const dk_sample_slot_state *in)
{
    dk_sample_slot_state state = dk_sample_slot_state_init();
    int32_t status;
    char secs[8];
    uint32_t tn = 0;
    out->left[0] = out->name[0] = out->right[0] = 0;
    if (!in || !dk_ui_style_load(&state, sizeof state, in, DK_SAMPLE_SLOT_STATE_SIZE_V1,
                                 "sample_slot_stat"))
        return;
    status = state.status;
    out->left[0] = (char)('0' + index / 10 % 10);
    out->left[1] = (char)('0' + index % 10);
    out->left[2] = current ? '>' : 0;
    out->left[3] = 0;
    if (status == DK_SAMPLE_UNUSED) {
        dk_text_copy(out->name, sizeof out->name, "-");
        return;
    }
    dk_text_copy(out->name, sizeof out->name, state.name ? state.name : "");
    if (status < 0) {
        char tail[20];
        err_tail(tail, status);
        dk_text_copy(out->right, sizeof out->right, tail);
    } else if (status == DK_SAMPLE_QUEUED) {
        dk_text_copy(out->right, sizeof out->right, "QUEUED");
    } else if (status == DK_SAMPLE_LOADING) {
        dk_text_copy(out->right, sizeof out->right, "LOADING...");
    } else if (status == DK_SAMPLE_READY) {
        dk_text_secs(secs, state.frames, state.rate);
        tn = dk_text_append(out->right, sizeof out->right, tn, state.channels == 2 ? "S " : "M ");
        dk_text_append(out->right, sizeof out->right, tn, secs);
    }
}

/* ---- the INFO lines ---- */

/* One walk over the lines of a page: `n` counts the lines given so far, and line `want` is copied into `out` (cut to `cap`) when it comes. A count is a walk with no `out`. The slot and the
   file give their lines in the order they show, so the count and the text come from the same code. */
typedef struct info_walk {
    uint32_t want, n, cap;
    char *out;
} info_walk;

static void info_put(info_walk *w, const char *text)
{
    if (w->out && w->n == w->want)
        dk_text_copy(w->out, w->cap, text);
    w->n++;
}

/* A line of three parts. */
static void info_put_parts(info_walk *w, const char *a, const char *b, const char *c)
{
    char line[48];
    uint32_t n = dk_text_append(line, sizeof line, 0, a);
    n = dk_text_append(line, sizeof line, n, b);
    dk_text_append(line, sizeof line, n, c);
    info_put(w, line);
}

/* The lines of a slot: its number, then EMPTY; or the name and the path (a slot with a file), the format and the length (a ready slot whose format is known), the state or the error. */
static uint32_t slot_walk(const dk_sample_slot_info *in, uint32_t want, char *out, uint32_t cap)
{
    dk_sample_slot_info s = dk_sample_slot_info_init();
    info_walk w = {want, 0, cap, out};
    char num[12], text[32];
    if (!in || !dk_ui_style_load(&s, sizeof s, in, DK_SAMPLE_SLOT_INFO_SIZE_V1, "sample_slot_info"))
        return 0;
    dk_text_utoa(num, (uint32_t)s.index);
    info_put_parts(&w, "SAMPLE ", num, "");
    if (s.status == DK_SAMPLE_UNUSED) {
        info_put(&w, "EMPTY");
        return w.n;
    }
    if (s.path && s.path[0]) {
        info_put(&w, dk_path_leaf(s.path));
        info_put(&w, s.path);
    }
    if (s.status == DK_SAMPLE_READY && s.rate) {
        dk_text_utoa(num, s.rate);
        info_put_parts(&w, s.channels == 2 ? "STEREO " : "MONO ", num, " HZ");
        dk_text_utoa(num, s.frames);
        info_put_parts(&w, num, " FRAMES", "");
        dk_text_secs(text, s.frames, s.rate);
        info_put_parts(&w, "LENGTH ", text, "");
    }
    if (s.status < 0) {
        dk_sample_slot_err_info(text, s.status);
        info_put(&w, "STATE");
        info_put(&w, text);
    } else {
        const char *state = s.status == DK_SAMPLE_QUEUED    ? "QUEUED"
                            : s.status == DK_SAMPLE_LOADING ? "LOADING"
                            : s.status == DK_SAMPLE_READY   ? "READY"
                                                            : 0;
        if (!state) { /* a status this runtime does not know shows its number */
            dk_text_utoa(num, (uint32_t)s.status);
            state = num;
        }
        info_put_parts(&w, "STATE ", state, "");
    }
    return w.n;
}

uint32_t dk_sample_slot_info_count(const dk_sample_slot_info *info)
{
    return slot_walk(info, 0, 0, 0);
}

void dk_sample_slot_info_line(const dk_sample_slot_info *info, uint32_t i, char *out, uint32_t cap)
{
    if (!out || cap == 0)
        return;
    out[0] = 0;
    slot_walk(info, i, out, cap);
}

/* The lines of a file: its name, its path (the folder and the name joined; "" when they do not fit a path) and, when the size is known, its size. */
static uint32_t file_walk(const dk_chooser_row *e, const char *dir, uint32_t want, char *out,
                          uint32_t cap)
{
    info_walk w = {want, 0, cap, out};
    char path[DK_CHOOSER_PATH], num[12];
    if (!e)
        return 0;
    info_put(&w, e->name);
    info_put(&w, dk_path_join(path, sizeof path, dir ? dir : "", e->name) ? path : "");
    if (e->size) {
        dk_text_utoa(num, e->size);
        info_put_parts(&w, "SIZE ", num, " BYTES");
    }
    return w.n;
}

uint32_t dk_sample_file_info_count(const dk_chooser_row *entry)
{
    return file_walk(entry, "", 0, 0, 0);
}

void dk_sample_file_info_line(const dk_chooser_row *entry, const char *dir, uint32_t i, char *out,
                              uint32_t cap)
{
    if (!out || cap == 0)
        return;
    out[0] = 0;
    file_walk(entry, dir, i, out, cap);
}
