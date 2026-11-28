/* The TBL list of WAVE: the stock SAMP flow (Digitakt II manual 9.7) over the module's pool as eight table pairs, on a module screen
   (dk_ui_view_open, <dk/platform/ui.h>) that the click on TBL opens. A row is one table: 1A, 1B, 2A .. 8B.

     UP, DOWN        move the outline (the list opens on table A of the track's pair; the pair's rows are marked with '>')
     YES             TBL of the track becomes the outlined row's pair (dk_param_set), the list closes
     NO              the list closes, nothing changes
     FUNC + YES      the +Drive browser for the outlined table: the SDK picker's slot list on that entry, where YES opens the browser and
                     YES on a file loads it into the entry (sdk/src/sample/picker.c)
     RIGHT           the table tools for the outlined table: GEN and CONVERT with the values of page 2 (src/wave_job.c), CLEAR
     TRIG keys       taken while the list is open

   The list holds the keys, so the page sees none and the click flow of dk_param_get/dk_param_set lasts until it closes. */
#include "tbl_list.h"
#include <dk/core/path.h>
#include <dk/core/text.h>
#include <dk/sample/picker.h>
#include "wave.h"
#include "wave_job.h"
#include "wt.h"

#define SLOTS 16
#define ROW_H 9
#define ROWS 6
#define TITLE_H 9

static dk_ui_view *g_view;
static uint32_t g_track;
static int32_t g_pair; /* the track's TBL when the list opened, -1: unknown */
static int32_t g_cursor;
static int32_t g_top;    /* the first row shown */
static int g_func;       /* FUNC is held */
static char g_path[256]; /* a pool path (at most 255 bytes) */
static char g_gen[24], g_convert[24];

static void list_draw(void *arg, const dk_canvas *c);
static int32_t list_key(void *arg, dk_key key, uint32_t flags);
static void list_closed(void *arg);

static const dk_ui_view_desc list_desc = {
    .flags = 0, .draw = list_draw, .key = list_key, .closed = list_closed, .arg = 0};

void tbl_list_fini(void)
{
    if (g_view)
        dk_ui_view_close(g_view);
    g_view = 0;
}

void tbl_list_open(uint32_t track)
{
    int32_t raw;
    if (!wave.pool || !wave.ui || g_view)
        return;
    raw = dk_param_get(track, WAVE_P_TBL);
    g_track = track;
    g_pair = DK_PARAM_IS_ERROR(raw) || raw < 0 ? -1 : (int32_t)(raw >> 8);
    g_cursor = g_pair < 0 ? 0 : g_pair * 2;
    g_top = g_cursor < ROWS ? 0 : g_cursor - ROWS + 2;
    g_func = 0;
    g_view = dk_ui_view_open(wave.ui, &list_desc);
}

/* One row: "1A>NAME" and, at the right edge, the table's frame count ("64", or "64R" for a raw table without mips), "-" for an empty
   entry, "..." while it loads, "ERR" for a failed load, "SMP" for a sample too short to be a table. */
static void row_text(char *name, char *tail, int32_t slot)
{
    int32_t st = dk_sample_pool_status(wave.pool, (uint32_t)slot);
    dk_sample_info info = {0, 0, 0, 0};
    uint32_t n = 0;
    int mips = 0;
    name[n++] = (char)('1' + slot / 2);
    name[n++] = (char)('A' + slot % 2);
    name[n++] = slot / 2 == g_pair ? '>' : ' ';
    name[n] = 0;
    tail[0] = 0;
    if (st == DK_SAMPLE_UNUSED) {
        dk_text_append(name, 24, n, "-");
        return;
    }
    if (dk_sample_pool_path(wave.pool, (uint32_t)slot, g_path, sizeof g_path) >= 0)
        dk_text_trunc(name + n, dk_path_leaf(g_path), 14);
    if (st == DK_SAMPLE_READY && dk_sample_pool_info(wave.pool, (uint32_t)slot, &info) >= 0) {
        unsigned frames = wt_shape(info.frames, &mips);
        if (!frames)
            dk_text_copy(tail, 8, "SMP");
        else {
            uint32_t t = dk_text_utoa(tail, frames);
            if (!mips)
                dk_text_append(tail, 8, t, "R");
        }
    } else
        dk_text_copy(tail, 8, st < 0 ? "ERR" : "...");
}

static void list_draw(void *arg, const dk_canvas *c)
{
    char name[24], tail[8];
    (void)arg;
    c->fill_rect(0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    c->text(4, 1, "TABLES");
    c->invert_rect(0, 0, (int32_t)c->width - 1, TITLE_H - 2);
    for (int32_t r = 0; r < ROWS && g_top + r < SLOTS; r++) {
        int32_t slot = g_top + r, y = TITLE_H + 1 + r * ROW_H;
        row_text(name, tail, slot);
        c->text(4, y + 1, name);
        c->text((int32_t)c->width - 5 - c->text_width(tail), y + 1, tail);
        if (slot == g_cursor)
            c->frame_rect(1, y - 1, (int32_t)c->width - 2, y + ROW_H - 2, 1);
    }
}

static void move(int32_t d)
{
    int32_t next = g_cursor + d;
    if (next < 0 || next >= SLOTS)
        return; /* clamps, as the stock list */
    g_cursor = next;
    if (g_cursor < g_top)
        g_top = g_cursor;
    if (g_cursor >= g_top + ROWS)
        g_top = g_cursor - ROWS + 1;
}

static void set_pair(int32_t slot)
{
    int32_t rc = dk_param_set(g_track, WAVE_P_TBL, (slot / 2) << 8);
    if (rc == DK_PARAM_E_HELD)
        dk_ui_toast(wave.ui, "RELEASE TRIG TO SET TBL");
    else if (rc < 0)
        dk_ui_toast(wave.ui, "TBL NOT SET");
}

static void picked(void *arg, int32_t index)
{
    (void)arg;
    set_pair(index);
}

/* The tools popup of RIGHT: 0 GEN, 1 CONVERT, 2 CLEAR, for the table in `arg`. */
static void tool_picked(void *arg, int32_t index)
{
    unsigned slot = (unsigned)(uintptr_t)arg;
    if (index == 2) {
        (void)dk_sample_pool_clear(wave.pool, slot);
        wave_job_keep(slot, 0);
    } else if (wave_job_start(index == 0 ? WAVE_JOB_GEN : WAVE_JOB_CONVERT, slot) == 0)
        set_pair((int32_t)slot);
}

static void open_tools(int32_t slot)
{
    static const char *items[3] = {g_gen, g_convert, "CLEAR"};
    static char title[12];
    char number[12];
    uint32_t n = dk_text_append(g_gen, sizeof g_gen, 0, "GEN ");
    dk_text_utoa(number, 10000u + wave_tool.seed);
    n = dk_text_append(g_gen, sizeof g_gen, n, number + 1);
    n = dk_text_append(g_gen, sizeof g_gen, n, "  ");
    dk_text_utoa(number, wave_tools_frames());
    dk_text_append(g_gen, sizeof g_gen, n, number);
    n = dk_text_append(g_convert, sizeof g_convert, 0, "CONVERT ");
    n = dk_text_append(g_convert, sizeof g_convert, n,
                       wave_mode_name[wave_tool.mode % WT_CONV_MODES]);
    n = dk_text_append(g_convert, sizeof g_convert, n, "  ");
    dk_text_append(g_convert, sizeof g_convert, n, number);
    dk_text_copy(title, sizeof title, "TABLE 1A");
    title[6] = (char)('1' + slot / 2);
    title[7] = (char)('A' + slot % 2);
    (void)dk_ui_choice(wave.ui, title, items, 3, tool_picked, (void *)(uintptr_t)slot);
}

/* no jump table: five dense keys compile to a table in the code, which the pack's instruction check refuses */
__attribute__((optimize("no-jump-tables"))) static int32_t list_key(void *arg, dk_key key,
                                                                    uint32_t flags)
{
    int down = (flags & DK_UI_KEY_DOWN) != 0;
    int32_t slot = g_cursor;
    (void)arg;
    if (key == DK_KEY_FUNC) {
        g_func = down;
        return 1;
    }
    if (key >= DK_KEY_TRIG1 && key <= DK_KEY_TRIG16)
        return 1;
    if (!down)
        return key == DK_KEY_UP || key == DK_KEY_DOWN || key == DK_KEY_YES || key == DK_KEY_NO ||
               key == DK_KEY_RIGHT;
    if (key == DK_KEY_UP || key == DK_KEY_DOWN) {
        move(key == DK_KEY_UP ? -1 : 1);
        return 1;
    }
    if (key == DK_KEY_NO)
        dk_ui_view_close(g_view);
    else if (key == DK_KEY_RIGHT) {
        dk_ui_view_close(g_view);
        open_tools(slot);
    } else if (key == DK_KEY_YES) {
        if (g_func) {
            dk_ui_view_close(g_view);
            dk_sample_picker_open_pool(slot, picked, 0);
        } else {
            set_pair(slot);
            dk_ui_view_close(g_view);
        }
    } else
        return 0;
    return 1;
}

static void list_closed(void *arg)
{
    (void)arg;
    g_view = 0;
}
