/* Host test of the life of the stock popup and progress windows of core/ui (popup_window.c, progress_window.c, window_life.c, window_pool.c: the sources the module links, included here) over a
   fake of the firmware that models what the real objects do to memory: the make_shared block and its use count, the view manager's list and its sweep, the window's destructor (the std::string
   that it owns), and the std::strings core/ui makes for the constructor. The vtable calls (detach callback, close) are the test's own functions, because a vtable word is 32 bits.
   What it proves is the pairing and the order of the calls the device makes: a string made is destroyed, a block built is released, the sweep (not our call) destroys the window and runs its detach
   callback, and when the last window is swept the heap is what it was. The device itself shows the same at the assembly level only through a booted firmware (docs/design/design-system.md section 12,
   rule 6: no harness constructs firmware views, so this is the deepest level that can; the ui-demo device test shows the windows on the screen). */
#pragma GCC diagnostic ignored "-Wpointer-to-int-cast"
#pragma GCC diagnostic ignored "-Wint-to-pointer-cast"
#pragma GCC diagnostic ignored "-Wvoid-pointer-to-int-cast"
#pragma GCC diagnostic ignored "-Wunused-parameter"
#pragma GCC diagnostic ignored "-Wunused-function"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define dk_ui_popup_open wl_ui_popup_open
#define dk_ui_popup_close wl_ui_popup_close
#define dk_ui_progress_open wl_ui_progress_open
#define dk_ui_progress_set wl_ui_progress_set
#define dk_ui_progress_close wl_ui_progress_close

#include "../../../src/fw_block.c"
#include "../../../src/window_pool.c"
#include "../../../src/window_life.c"
#include "../../../src/popup_window.c"
#include "../../../src/progress_window.c"

#define MAX_BLK 16
#define MAX_LOG 64
#define MAX_STR 16

/* the fake firmware */
static struct {
    uint8_t *blk[MAX_BLK]; /* every block ever made, live or not */
    int blk_live[MAX_BLK];
    int n_blk;
    int heap_live; /* allocations not freed */
    int str_made, str_freed;
    char str_text[MAX_STR][DK_UI_ROW + 1];
    uint32_t str_state[MAX_STR]; /* 1 live, 2 destroyed */
    int n_str;
    int list[MAX_BLK]; /* the view manager: block indexes, bottom first */
    int n_list;
    int fail_push;
    int closing[MAX_BLK];
    uint32_t handle_of[MAX_BLK]; /* detach callback registered: the word it gets */
    int detach_added[MAX_BLK];
    int ctor_text[MAX_BLK]; /* the string index a popup ctor read, -1 */
    char title[MAX_BLK][DK_UI_ROW + 1];
    int obj_kind[MAX_BLK]; /* 1 popup, 2 progress, 0 not constructed */
    int dtor_ran[MAX_BLK];
    int value[MAX_BLK], max[MAX_BLK], sets[MAX_BLK];
    int closes_called;
    char log[MAX_LOG][24];
    int n_log;
} f;

static void note(const char *what)
{
    if (f.n_log < MAX_LOG)
        strncpy(f.log[f.n_log++], what, 23);
}

static int block_of_obj(const uint8_t *obj)
{
    for (int i = f.n_blk - 1; i >= 0; i--) /* newest first: the allocator reuses an address */
        if (f.blk[i] + 0x10 == obj)
            return i;
    return -1;
}

/* a block is found by the 32-bit word the firmware's shared_ptr holds (the pointer truncated on the host) */
static int block_of_word(uint32_t w)
{
    for (int i = f.n_blk - 1; i >= 0; i--)
        if ((uint32_t)(uintptr_t)f.blk[i] == w)
            return i;
    return -1;
}

const uint8_t fw_confirm_cb_vt = 0;

uint8_t *dk_fw_mem_new(uint32_t size)
{
    uint8_t *p = calloc(1, size);
    if (size >= 0x10 && f.n_blk < MAX_BLK) {
        f.blk[f.n_blk] = p;
        f.blk_live[f.n_blk++] = 1;
    }
    f.heap_live++;
    note("mem_new");
    return p;
}

void dk_fw_mem_free(uint8_t *p)
{
    int i = -1;
    for (int k = 0; k < f.n_blk; k++)
        if (f.blk[k] == p)
            i = k;
    if (i >= 0)
        f.blk_live[i] = 0;
    f.heap_live--;
    note("mem_free");
    free(p);
}

void dk_fw_string_std_string_ctor(uint32_t *s, const char *cstr, const uint8_t *alloc)
{
    int i = f.n_str++;
    strncpy(f.str_text[i], cstr, DK_UI_ROW);
    f.str_state[i] = 1;
    *s = (uint32_t)(0xC0DE0000u + (uint32_t)i); /* the word names the string */
    f.str_made++;
    note("str_ctor");
}

void dk_fw_string_std_string_dtor(uint32_t *s)
{
    f.str_state[*s - 0xC0DE0000u] = 2;
    f.str_freed++;
    note("str_dtor");
}

uint8_t *dk_fw_view_brain_instance(void)
{
    static uint8_t b[8];
    return b;
}

uint8_t *dk_fw_view_brain_view_manager(uint8_t *brain)
{
    static uint8_t m[8];
    return m;
}

/* The manager keeps a copy: one more use. A refused push keeps nothing. */
uint32_t dk_fw_view_view_controller_push(uint8_t *mgr, const shared_ptr *sp, uint32_t exclusive)
{
    int i = block_of_word(sp->ctl);
    note("push");
    if (f.fail_push || i < 0)
        return 0;
    ((uint32_t *)f.blk[i])[1]++;
    f.list[f.n_list++] = i;
    return 1;
}

/* dispose, then destroy, as the control block does when the last use goes: the window's destructor (it owns its std::string), then the block is freed. */
static void drop_use(int i)
{
    uint32_t *b = (uint32_t *)f.blk[i];
    if (--b[1] == 0) {
        f.dtor_ran[i] = 1;
        note("dtor");
        dk_fw_mem_free(f.blk[i]);
    }
}

void dk_fw_string_shared_ptr_release(uint32_t *ctl)
{
    int i = block_of_word(*ctl);
    note("release");
    if (i >= 0)
        drop_use(i);
}

void dk_fw_window_popup_text_ctor(uint8_t *this, const uint32_t *text)
{
    int i = block_of_obj(this);
    f.obj_kind[i] = 1;
    f.ctor_text[i] = (int)(*text - 0xC0DE0000u);
    note("popup_ctor");
}

void dk_fw_window_progress_ctor(uint8_t *this, const char *title)
{
    int i = block_of_obj(this);
    f.obj_kind[i] = 2;
    strncpy(f.title[i], title, DK_UI_ROW);
    f.max[i] = 1;
    note("progress_ctor");
}

void dk_fw_window_progress_set(uint8_t *this, int32_t value, int32_t max)
{
    int i = block_of_obj(this);
    f.value[i] = value;
    f.max[i] = max;
    f.sets[i]++;
}

void ui_win_detach_add(uint8_t *win, uint32_t handle)
{
    int i = block_of_obj(win);
    f.handle_of[i] = handle;
    f.detach_added[i] = 1;
    note("detach_add");
}

void ui_win_close(uint8_t *win)
{
    f.closing[block_of_obj(win)] = 1;
    f.closes_called++;
    note("close");
}

/* ---- the test's side ---- */

void wl_reset(void)
{
    /* free what a failed test left (the real firmware frees through the manager) */
    for (int i = 0; i < f.n_blk; i++)
        if (f.blk_live[i])
            free(f.blk[i]);
    memset(&f, 0, sizeof f);
    memset(&g_windows, 0, sizeof g_windows);
    for (int i = 0; i < MAX_BLK; i++)
        f.ctor_text[i] = -1;
}

/* The firmware's sweep: every window flagged for removal runs its detach callback (our word is the handle), leaves the list, and drops the manager's use. */
void wl_sweep(void)
{
    int keep[MAX_BLK], n = 0;
    for (int k = 0; k < f.n_list; k++) {
        int i = f.list[k];
        if (!f.closing[i]) {
            keep[n++] = i;
            continue;
        }
        ui_window_gone(f.handle_of[i]); /* slot 7: the detach callbacks */
        note("sweep");
        drop_use(i);
    }
    memcpy(f.list, keep, sizeof keep);
    f.n_list = n;
}

/* the window closes itself (timeout, NO): it only flags itself, as slot 10 does */
void wl_fw_close(int i)
{
    f.closing[i] = 1;
}

int wl_blocks(void) { return f.n_blk; }
int wl_heap(void) { return f.heap_live; }
int wl_str_made(void) { return f.str_made; }
int wl_str_freed(void) { return f.str_freed; }
int wl_dtors(void)
{
    int n = 0;
    for (int i = 0; i < f.n_blk; i++)
        n += f.dtor_ran[i];
    return n;
}
int wl_closes(void) { return f.closes_called; }
int wl_on_stack(void) { return f.n_list; }
int wl_kind(int i) { return f.obj_kind[i]; }
int wl_detach_added(int i) { return f.detach_added[i]; }
int wl_sets(int i) { return f.sets[i]; }
int wl_value(int i) { return f.value[i]; }
int wl_max(int i) { return f.max[i]; }
void wl_fail_push(int on) { f.fail_push = on; }
const char *wl_title(int i) { return f.title[i]; }
const char *wl_popup_text(int i) { return f.ctor_text[i] < 0 ? "" : f.str_text[f.ctor_text[i]]; }
const char *wl_log(int i) { return i < f.n_log ? f.log[i] : ""; }
int wl_log_len(void) { return f.n_log; }

/* the module calls */
uintptr_t wl_popup_open(uintptr_t owner, const char *text)
{
    return (uintptr_t)wl_ui_popup_open((dk_ui *)owner, text);
}
void wl_popup_close(uintptr_t h) { wl_ui_popup_close((dk_ui_popup *)h); }
uintptr_t wl_progress_open(uintptr_t owner, const char *title)
{
    return (uintptr_t)wl_ui_progress_open((dk_ui *)owner, title);
}
void wl_progress_set(uintptr_t h, int32_t v, int32_t m) { wl_ui_progress_set((dk_ui_progress *)h, v, m); }
void wl_progress_close(uintptr_t h) { wl_ui_progress_close((dk_ui_progress *)h); }
void wl_unload(uintptr_t owner) { ui_window_drop_owner(owner); }
