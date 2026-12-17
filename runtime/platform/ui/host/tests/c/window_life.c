/* Host test of the stock popup and progress windows of core/ui (popup_window.c, progress_window.c, progress_range.c, window_life.c, window_pool.c: the sources the module links, included here)
   over a fake of the firmware that records the calls core/ui makes: the make_shared block it builds, the std::strings it makes and destroys, the push (the manager's list), the detach
   callback it registers, the close (slot 10, which only flags) and our own release of the use count we hold. The vtable calls (detach callback, close) are the test's own functions, because a
   vtable word is 32 bits.
   What it proves is what OUR code decides: the pool slots and handles (serials, never reused), the order of open, close, unload, full table and refused push, that our close calls the firmware
   close at most once per window and nothing else (the fake has no destructor to call: the firmware's sweep alone removes a window), that the use count we hold is released exactly once, and
   that a string we made is destroyed. It does not prove the firmware's destructor or the heap: the fake models neither. Those are shown on the device (ui-demo windows.device.test.ts: the
   free heap returns to its start after a window closes and the sweep ran, and after an unload with a window open). No harness constructs firmware views (docs/design/design-system.md
   section 12, rule 6). */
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
#include "../../../src/progress_range.c"
#include "../../../src/progress_window.c"

#define MAX_BLK 16
#define MAX_LOG 64
#define MAX_STR 16

/* the fake firmware */
static struct {
    uint8_t *blk[MAX_BLK]; /* every block ever made */
    int n_blk;
    int released[MAX_BLK]; /* our releases of the use count we hold, per block */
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
    if (size >= 0x10 && f.n_blk < MAX_BLK)
        f.blk[f.n_blk++] = p;
    note("mem_new");
    return p;
}

/* the firmware frees a window in its sweep: core/ui never frees one, and the test frees the memory in wl_reset */
void dk_fw_mem_free(uint8_t *p)
{
    note("mem_free");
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

/* The manager keeps a copy. A refused push keeps nothing. */
uint32_t dk_fw_view_view_controller_push(uint8_t *mgr, const shared_ptr *sp, uint32_t exclusive)
{
    int i = block_of_word(sp->ctl);
    note("push");
    if (f.fail_push || i < 0)
        return 0;
    f.list[f.n_list++] = i;
    return 1;
}

/* our own release of the use count the block was made with */
void dk_fw_string_shared_ptr_release(uint32_t *ctl)
{
    int i = block_of_word(*ctl);
    note("release");
    if (i >= 0)
        f.released[i]++;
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
    for (int i = 0; i < f.n_blk; i++)
        free(f.blk[i]);
    memset(&f, 0, sizeof f);
    memset(&g_windows, 0, sizeof g_windows);
    for (int i = 0; i < MAX_BLK; i++)
        f.ctor_text[i] = -1;
}

/* The firmware's sweep: every window flagged for removal runs its detach callback (our word is the handle) and leaves the list. */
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
    }
    memcpy(f.list, keep, sizeof keep);
    f.n_list = n;
}

/* the window closes itself (timeout, NO): it only flags itself, as slot 10 does (it sets two bytes to 1: finding 188, section 2.5) */
void wl_fw_close(int i)
{
    f.closing[i] = 1;
}

int wl_blocks(void)
{
    return f.n_blk;
}
int wl_str_made(void)
{
    return f.str_made;
}
int wl_str_freed(void)
{
    return f.str_freed;
}
int wl_released(int i)
{
    return f.released[i];
}
int wl_flagged(int i)
{
    return f.closing[i];
}
int wl_slots_in_use(void)
{
    int n = 0;
    for (int i = 0; i < DK_UI_WINDOWS; i++)
        n += g_windows.slot[i].state != SLOT_FREE;
    return n;
}
int wl_closes(void)
{
    return f.closes_called;
}
int wl_on_stack(void)
{
    return f.n_list;
}
int wl_kind(int i)
{
    return f.obj_kind[i];
}
int wl_detach_added(int i)
{
    return f.detach_added[i];
}
int wl_sets(int i)
{
    return f.sets[i];
}
int wl_value(int i)
{
    return f.value[i];
}
int wl_max(int i)
{
    return f.max[i];
}
void wl_fail_push(int on)
{
    f.fail_push = on;
}
const char *wl_title(int i)
{
    return f.title[i];
}
const char *wl_popup_text(int i)
{
    return f.ctor_text[i] < 0 ? "" : f.str_text[f.ctor_text[i]];
}
const char *wl_log(int i)
{
    return i < f.n_log ? f.log[i] : "";
}
int wl_log_len(void)
{
    return f.n_log;
}

/* the module calls */
uintptr_t wl_popup_open(uintptr_t owner, const char *text)
{
    return (uintptr_t)wl_ui_popup_open((dk_ui *)owner, text);
}
void wl_popup_close(uintptr_t h)
{
    wl_ui_popup_close((dk_ui_popup *)h);
}
uintptr_t wl_progress_open(uintptr_t owner, const char *title)
{
    return (uintptr_t)wl_ui_progress_open((dk_ui *)owner, title);
}
void wl_progress_set(uintptr_t h, int32_t v, int32_t m)
{
    wl_ui_progress_set((dk_ui_progress *)h, v, m);
}
void wl_progress_close(uintptr_t h)
{
    wl_ui_progress_close((dk_ui_progress *)h);
}
void wl_unload(uintptr_t owner)
{
    ui_window_drop_owner(owner);
}
