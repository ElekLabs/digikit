/* core/voice-pool: NOTE EDIT, the notes of one trig (notes.h) on a screen of their own, as the Digitone II's NOTE EDIT. In GRID RECORDING, hold a trig of
   an audio track and press KEYBOARD: the screen lists every note of the trig (note, velocity, length; a value the note takes from the trig is in
   brackets). UP/DOWN or DATA ENTRY selects a note; knob A turns its pitch, B its velocity, C its length (FUNC: an octave, 10, 8 at a time); YES adds a
   note (the next free semitone above the highest, velocity and length from the trig), FUNC + NO deletes the selected one; NO or letting go of the trig
   leaves. KEYBOARD's own action (keyboard mode, on its release) is not run while the screen is open; it would end grid recording anyway.

   Every change writes the whole list through nl_write (the stock list writer after a check that the pool has the entries): element 0 keeps the
   absolute note, every element entry 0's micro, a trig keeps at least four entries (padding note 0xff, as stock). A change the pool cannot take writes
   nothing and the screen says NOTE POOL FULL.

   The key poll (once per UI pass, dkrt_poll_add) starts the first time the DIGIKIT menu calls voice_pool_ctl (ctl.c, at boot). UI task only. */
#include <stdint.h>
#include <dk/platform/ui.h>

#include "dk_ui_core.h"
#include "dkrt.h"
#include "notes.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

/* Anchors (module.toml [object.externs]). They return their value in d0: declared as integers. */
extern uint32_t vp_ed_ui_states(void);
extern uint32_t vp_ed_grid_rec(uint32_t ui_states);
extern int32_t vp_ed_held_step(uint32_t ui_states);
extern uint32_t vp_ed_project(void);
extern uint32_t vp_ed_active_track(uint32_t project);
extern uint32_t vp_ed_key_down(uint32_t key);
extern void vp_ed_step_action(uint32_t ui_states, int32_t step, uint32_t action);
extern uint32_t vp_stock_not_midi(void *obj, uint32_t track);
extern uint32_t vp_trig_on(void *track, int32_t step);
extern const uint32_t vp_len_table[129];
extern void vp_ed_filter_ctor(uint8_t *filter);
extern int32_t vp_ed_filter(uint8_t *filter, uint32_t knob, int32_t count, const uint8_t *cfg,
                            uint32_t pushed);
extern uint32_t vp_ed_value_class(uint32_t code);

#define BYTE(x) ((x) & 0xffu)
#define SEQ_OBJ 0xf4 /* project + 0xf4: the argument of track_not_midi */
#define UI_KB_HELD                                                                                 \
    0x2cc /* UIStates: KEYBOARD pressed (set on its press, the toggle runs on its release) */
#define LEN_ONE 2700000u /* the length counter of one step (index 14) */
#define ROWS 6           /* note rows on the screen */
#define MSG_FRAMES 60    /* frames a message stays */

static dk_ui_view *g_view;
static uint8_t *g_tr; /* the track object */
static int32_t g_step;
static int32_t g_sel, g_top;
static uint32_t g_kb, g_frames, g_msg_at;
static const char *g_msg;
static uint8_t g_polling;
/* Read by the device test: opens, writes, refused writes (pool full or 16 notes), closes, the selected row. */
uint32_t vp_edit_stats[5];

typedef struct {
    int16_t note; /* absolute */
    uint8_t vel, len;
} row;

static nl_elem g_l[NL_READ];
static row g_rows[NL_MAX];

/* The notes of the trig now (padding left out), entry 0's micro in *micro. */
static uint32_t trig_byte(uint32_t off, uint32_t dflt);
static int16_t g_base =
    -1; /* the track's note when element 0 takes it (note 0xff, a fresh grid trig), else -1 */

/* The notes of the trig now (padding left out), entry 0's micro in *micro. Element 0 with note 0xff plays the track's note: row 0 shows that. */
static uint32_t rows_read(uint8_t *micro)
{
    uint32_t n = nl_read(g_tr, g_step, g_l, NL_READ), k, r = 0;
    int32_t base;
    *micro = n ? g_l[0].micro : 0;
    if (!n)
        return 0;
    g_base = g_l[0].note == NL_NONE ? (int16_t)trig_byte(0x485, 60) : -1;
    base = g_base >= 0 ? g_base : g_l[0].note;
    for (k = 0; k < n && r < NL_MAX; k++) {
        if (k && g_l[k].note == NL_NONE)
            continue;
        int32_t v = k ? base + g_l[k].note - NL_REL : base;
        g_rows[r].note =
            (int16_t)(v < 0     ? 0
                      : v > 127 ? 127
                                : v); /* out of range (a poked list): shown and written in range */
        g_rows[r].vel = g_l[k].vel;
        g_rows[r].len = g_l[k].len;
        r++;
    }
    return r;
}

static void say(const char *m)
{
    g_msg = m;
    g_msg_at = g_frames;
}

/* The list of `n` rows written whole; 0 when it could not be (a note out of range, or the pool is full). */
static int rows_write(uint32_t n, uint8_t micro)
{
    uint32_t k, m = n < NL_STOCK ? NL_STOCK : n;
    if (!n)
        return 0;
    for (k = 0; k < n; k++) {
        int32_t rel = g_rows[k].note - g_rows[0].note + NL_REL;
        if (g_rows[k].note < 0 || g_rows[k].note > 127 ||
            (k && (rel < 0 || rel > 127 || rel == NL_NONE)))
            return 0;
        g_l[k].note = (uint8_t)(k ? rel : g_rows[0].note == g_base ? NL_NONE : g_rows[0].note);
        g_l[k].vel = g_rows[k].vel;
        g_l[k].len = g_rows[k].len;
        g_l[k].micro = micro;
    }
    for (; k < m; k++) { /* stock padding */
        g_l[k].note = NL_NONE;
        g_l[k].vel = g_rows[0].vel;
        g_l[k].len = g_rows[0].len;
        g_l[k].micro = micro;
    }
    if (nl_write(g_tr, g_step, g_l, m) < 0) {
        vp_edit_stats[2]++;
        say("NOTE POOL FULL");
        return 0;
    }
    vp_edit_stats[1]++;
    return 1;
}

static int32_t clamp(int32_t v, int32_t lo, int32_t hi)
{
    return v < lo ? lo : v > hi ? hi : v;
}

/* A velocity or length byte with bit 7 is the trig's: shown and edited from the value it plays (the track's, as the block interrupt reads it). */
static uint32_t trig_byte(uint32_t off, uint32_t dflt)
{
    /* the track's data: the track object's getter (vtable + 0x28), as the stock LEN default 0x40054072 reads +0x481 */
    uint32_t (*get)(void *) = *(uint32_t (**)(void *))(*(uint8_t **)g_tr + 0x28);
    const uint8_t *d = (const uint8_t *)get(g_tr);
    return d && (int8_t)d[off] >= 0 ? d[off] : dflt;
}
static int32_t trig_vel(void)
{
    return (int32_t)trig_byte(0x480, 100);
}
static int32_t trig_len(void)
{
    return (int32_t)trig_byte(0x481, 14);
}

static int has_note(uint32_t n, int32_t note)
{
    for (uint32_t k = 0; k < n; k++)
        if (g_rows[k].note == note)
            return 1;
    return 0;
}

static void edit(int32_t what, int32_t d)
{
    uint8_t micro;
    uint32_t n = rows_read(&micro);
    if (!n)
        return;
    g_sel = clamp(g_sel, 0, (int32_t)n - 1);
    row *r = &g_rows[g_sel];
    if (what == 0) { /* pitch: the next note that is not in the list */
        int32_t v = r->note;
        do
            v += d;
        while (v >= 0 && v <= 127 && has_note(n, v));
        if (v < 0 || v > 127)
            return;
        r->note = (int16_t)v;
    } else if (what == 1)
        r->vel = (uint8_t)clamp(((int8_t)r->vel >= 0 ? r->vel : trig_vel()) + d, 1, 127);
    else
        r->len = (uint8_t)clamp(((int8_t)r->len >= 0 ? r->len : trig_len()) + d, 0, 127);
    rows_write(n, micro);
}

static void add(void)
{
    uint8_t micro;
    uint32_t n = rows_read(&micro);
    int32_t top = -1;
    if (!n)
        return;
    if (n >= NL_MAX) {
        vp_edit_stats[2]++;
        say("MAX NOTES REACHED");
        return;
    }
    for (uint32_t k = 0; k < n; k++)
        if (g_rows[k].note > top)
            top = g_rows[k].note;
    int32_t v = top + 1;
    while (v <= 127 && (has_note(n, v) || v - g_rows[0].note + NL_REL > 126))
        v++;
    if (v > 127) {
        for (v = g_rows[0].note - 1; v >= 0 && has_note(n, v); v--)
            ;
        if (v < 0 || v - g_rows[0].note + NL_REL < 0)
            return;
    }
    g_rows[n].note = (int16_t)v;
    g_rows[n].vel = NL_NONE;
    g_rows[n].len = NL_NONE;
    if (rows_write(n + 1, micro))
        g_sel = (int32_t)n;
}

static void del(void)
{
    uint8_t micro;
    uint32_t n = rows_read(&micro);
    if (n < 2) /* the trig keeps its note */
        return;
    g_sel = clamp(g_sel, 0, (int32_t)n - 1);
    for (uint32_t k = (uint32_t)g_sel; k + 1 < n; k++)
        g_rows[k] = g_rows[k + 1];
    if (rows_write(n - 1, micro) && g_sel >= (int32_t)n - 1)
        g_sel = (int32_t)n - 2;
}

/* -- drawing -- */

static char *put(char *p, const char *s)
{
    while (*s)
        *p++ = *s++;
    return p;
}

static char *put_u(char *p, uint32_t v, uint32_t digits)
{
    char b[10];
    uint32_t i = 0;
    do
        b[i++] = (char)('0' + v % 10);
    while ((v /= 10) || i < digits);
    while (i)
        *p++ = b[--i];
    return p;
}

/* A note as the TRIG page's NOTE names it: "C 5" for 60, "C#5". */
static void note_name(char *p, int32_t note)
{
    static const char names[] = "C C#D D#E F F#G G#A A#B ";
    note = note < 0 ? 0 : note > 127 ? 127 : note;
    p[0] = names[2 * (note % 12)];
    p[1] = names[2 * (note % 12) + 1];
    put_u(p + 2, (uint32_t)(note / 12), 1)[0] = 0;
}

/* A length as the TRIG page's LEN: steps of the counter table, INF at 127. */
static void len_name(char *p, uint32_t len)
{
    uint32_t c = vp_len_table[(len > 127 ? 127 : len) + 1];
    if (!c) {
        put(p, "INF")[0] = 0;
        return;
    }
    uint32_t m =
        (uint32_t)(((uint64_t)c * 1000u + LEN_ONE / 2) / LEN_ONE); /* thousandths of a step */
    if (m < 10000) {
        p = put_u(p, m / 1000, 1);
        *p++ = '.';
        p = m < 1000 ? put_u(p, m % 1000, 3) : put_u(p, (m % 1000) / 10, 2);
    } else if (m < 100000) {
        p = put_u(p, m / 1000, 1);
        *p++ = '.';
        p = put_u(p, (m % 1000) / 100, 1);
    } else
        p = put_u(p, (m + 500) / 1000, 1);
    *p = 0;
}

static void cell(const dk_canvas *c, int32_t right, int32_t y, const char *t, int inherited)
{
    char b[16], *p = b;
    if (inherited)
        *p++ = '(';
    p = put(p, t);
    if (inherited)
        *p++ = ')';
    *p = 0;
    c->text(right - c->text_width(b), y, b);
}

static void draw(void *arg, const dk_canvas *c)
{
    (void)arg;
    uint8_t micro;
    char b[24], *p;
    int32_t w = (int32_t)c->width, n;
    g_frames++;
    n = (int32_t)rows_read(&micro);
    c->fill_rect(0, 0, w - 1, (int32_t)c->height - 1, 0);
    /* the title bar */
    c->text(2, 1, "NOTE EDIT");
    p = put(b, "STEP ");
    p = put_u(p, (uint32_t)g_step + 1, 1);
    *p = 0;
    c->text(w - 2 - c->text_width(b), 1, b);
    c->invert_rect(0, 0, w - 1, 7);
    /* the column heads */
    c->text(10, 8, "NOTE");
    c->text(62 - c->text_width("VEL"), 8, "VEL");
    c->text(108 - c->text_width("LEN"), 8, "LEN");
    c->fill_rect(0, 15, w - 1, 15, 1);
    if (n <= 0)
        return;
    g_sel = clamp(g_sel, 0, n - 1);
    vp_edit_stats[4] = (uint32_t)g_sel;
    if (g_sel < g_top)
        g_top = g_sel;
    if (g_sel >= g_top + ROWS)
        g_top = g_sel - ROWS + 1;
    g_top = clamp(g_top, 0, n > ROWS ? n - ROWS : 0);
    for (int32_t i = 0; i < ROWS && g_top + i < n; i++) {
        const row *r = &g_rows[g_top + i];
        int32_t y = 17 + 8 * i;
        put_u(b, (uint32_t)(g_top + i + 1), 2)[0] = 0;
        c->text(1, y, b);
        b[0] = '(';
        note_name(b + 1, r->note);
        if (g_top + i == 0 && g_base >= 0) { /* the track's note */
            char *e = b;
            while (*e)
                e++;
            e[0] = ')';
            e[1] = 0;
            c->text(18 - c->text_width("("), y, b);
        } else
            c->text(18, y, b + 1);
        put_u(b, (uint32_t)((int8_t)r->vel >= 0 ? r->vel : trig_vel()), 1)[0] = 0;
        cell(c, 62, y, b, (int8_t)r->vel < 0);
        len_name(b, (uint32_t)((int8_t)r->len >= 0 ? r->len : trig_len()));
        cell(c, 108, y, b, (int8_t)r->len < 0);
        if (g_top + i == g_sel)
            c->invert_rect(0, y - 1, w - 5, y + 6);
    }
    if (n > ROWS) { /* the scroll bar */
        int32_t h = 48 * ROWS / n, y0 = 16 + (48 - h) * g_top / (n - ROWS);
        c->fill_rect(w - 2, y0, w - 1, y0 + h - 1, 1);
    }
    if (g_msg && g_frames - g_msg_at < MSG_FRAMES) {
        int32_t tw = c->text_width(g_msg);
        c->fill_rect((w - tw) / 2 - 4, 26, (w + tw) / 2 + 4, 38, 0);
        c->frame_rect((w - tw) / 2 - 4, 26, (w + tw) / 2 + 4, 38, 1);
        c->text((w - tw) / 2, 29, g_msg);
    }
}

/* -- input -- */

static uint64_t g_down; /* keys pressed while the screen is open */

static int32_t key(void *arg, dk_key k, uint32_t flags)
{
    (void)arg;
    int down = (flags & DK_UI_KEY_DOWN) != 0;
    int func = BYTE(vp_ed_key_down(DK_KEY_FUNC)) != 0;
    if (k >= DK_KEY_TRIG1 && k <= DK_KEY_TRIG16)
        return down; /* a release goes on: the grid lets go of its held trig and the poll closes the screen */
    if (k == DK_KEY_PLAY || k == DK_KEY_STOP)
        return 0; /* the transport works as on the stock screens */
    if (!down) { /* only the release of a key pressed here is ours (FUNC held before the screen opened goes on) */
        uint64_t b = (uint64_t)1 << ((uint32_t)k & 63);
        int ours = (g_down & b) != 0;
        g_down &= ~b;
        return ours;
    }
    g_down |= (uint64_t)1 << ((uint32_t)k & 63);
    if (k == DK_KEY_UP || k == DK_KEY_DOWN)
        g_sel += k == DK_KEY_UP ? -1 : 1;
    else if (k == DK_KEY_YES)
        add();
    else if (k == DK_KEY_NO) {
        if (func)
            del();
        else
            dk_ui_view_close(g_view);
    }
    return 1;
}

/* Turns go through the stock encoder filter with the TRIG page VEL's value class (code 21: a 0-127 parameter, 256 a step), as a stock knob turns: the
   first counts after rest are swallowed, a fast turn moves more. One filter object of our own (its 10 ms refill timer runs from the first open on). */
#define CODE_VEL 21
#define UNIT 256
static uint8_t g_filt[0x140] __attribute__((aligned(4)));
static uint8_t g_filt_made;
static int32_t g_acc[10];

static void turn(void *arg, uint32_t knob, int32_t count)
{
    (void)arg;
    const uint8_t *vc = (const uint8_t *)vp_ed_value_class(CODE_VEL);
    int func = BYTE(vp_ed_key_down(DK_KEY_FUNC)) != 0;
    int32_t d;
    if (knob > 9 || !vc)
        return;
    if (!g_filt_made) {
        vp_ed_filter_ctor(g_filt);
        g_filt_made = 1;
    }
    d = vp_ed_filter(g_filt, knob, count, *(const uint8_t *const *)(vc + 0x10), 0);
    if ((d < 0) != (g_acc[knob] < 0)) /* a turn back starts again */
        g_acc[knob] = 0;
    g_acc[knob] += d;
    d = g_acc[knob] / UNIT;
    g_acc[knob] -= d * UNIT;
    if (!d)
        return;
    if (knob == 9)
        g_sel += d;
    else if (knob == 1)
        edit(0, d * (func ? 12 : 1));
    else if (knob == 2)
        edit(1, d * (func ? 10 : 1));
    else if (knob == 3)
        edit(2, d * (func ? 8 : 1));
}

static void closed(void *arg)
{
    (void)arg;
    g_view = 0;
    vp_edit_stats[3]++;
}

static const dk_ui_view_desc desc = {
    .flags = 0, .draw = draw, .key = key, .closed = closed, .arg = 0};

static void ed_open(uint32_t ui, int32_t step)
{
    uint32_t project = vp_ed_project();
    uint8_t *tr = (uint8_t *)vp_ed_active_track(project);
    if (!tr || !BYTE(vp_stock_not_midi((uint8_t *)project + SEQ_OBJ, nl_track(tr))) ||
        !BYTE(vp_trig_on(tr, step)))
        return;
    g_tr = tr;
    g_step = step;
    g_sel = g_top = 0;
    g_msg = 0;
    g_down = (uint64_t)1 << DK_KEY_KEYBOARD; /* the press that opened it: its release is ours */
    g_view = dk_ui_view_open(dk_ui_core_handle(), &desc);
    if (!g_view)
        return;
    dk_ui_view_turns(g_view, turn, 0);
    /* The release of the trig does nothing (as after a p-lock): it would clear the trig. KEYBOARD's press is ours: its release does not reach the
       stock screen, so its pressed flag is cleared here. */
    vp_ed_step_action(ui, step, 0);
    ((uint8_t *)ui)[UI_KB_HELD] = 0;
    vp_edit_stats[0]++;
}

static void ed_poll(void)
{
    uint32_t ui = vp_ed_ui_states();
    uint32_t kb = BYTE(vp_ed_key_down(DK_KEY_KEYBOARD));
    if (g_view) {
        if (vp_ed_held_step(ui) != g_step)
            dk_ui_view_close(g_view);
    } else if (kb && !g_kb && ui && BYTE(vp_ed_grid_rec(ui))) {
        int32_t s = vp_ed_held_step(ui);
        if (s >= 0)
            ed_open(ui, s);
    }
    g_kb = kb;
}

void vp_edit_start(void)
{
    if (!g_polling && dkrt_poll_add((uintptr_t)ed_poll) == 0)
        g_polling = 1;
}
