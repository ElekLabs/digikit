/* Checks the chooser screen (sdk/src/chooser/screen.c) under the flow that uses it (chooser.c), over a view pool that closes late, as the device's does: a view that a key press asked to close
   leaves the screen at the release, so its `closed` can come after a new view is open. The chooser view component is a stub that keeps the flow's events. */
#include <assert.h>
#include <dk/chooser/chooser.h>
#include <string.h>

/* ---- the fake view pool ---- */

enum { VIEWS = 4 };
static struct fake_view {
    dk_ui_view_desc desc; /* copied, as the pool copies it */
    int open, closing;
} views[VIEWS];
static int opened;

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *d)
{
    struct fake_view *v = &views[opened % VIEWS];
    (void)ui;
    assert(!v->open);
    v->desc = *d;
    v->open = 1;
    v->closing = 0;
    opened++;
    return (dk_ui_view *)v;
}

void dk_ui_view_close(dk_ui_view *view)
{
    struct fake_view *v = (struct fake_view *)view;
    if (v->open)
        v->closing = 1;
}

static void gone(struct fake_view *v)
{
    assert(v->open);
    v->open = v->closing = 0;
    if (v->desc.closed)
        v->desc.closed(v->desc.arg);
}

/* The release of the key: view `i` (the order it was opened in) leaves the screen. */
static void release(int i)
{
    assert(views[i % VIEWS].closing);
    gone(&views[i % VIEWS]);
}

/* ---- the chooser view component and the other imports ---- */

static const dk_chooser_events *events[DK_CHOOSER_LEVELS];

int32_t dk_chooser_view_attach_sized(dk_chooser_view *v, dk_ui_view *view, const char *title,
                                     uint32_t size)
{
    (void)view;
    (void)title;
    v->size = size;
    return DK_OK;
}
void dk_chooser_view_set_level(dk_chooser_view *v, int32_t level, const dk_chooser_rows *rows,
                               const dk_chooser_events *e)
{
    (void)rows;
    v->lv[level].events = e;
    events[level] = e;
}
void dk_chooser_view_show(dk_chooser_view *v, int32_t level)
{
    v->shown = level;
}
void dk_chooser_view_set_folder(dk_chooser_view *v, const char *text)
{
    (void)v;
    (void)text;
}
void dk_chooser_view_select(dk_chooser_view *v, int32_t level, uint32_t row)
{
    (void)v;
    (void)level;
    (void)row;
}
uint32_t dk_chooser_view_selected(dk_chooser_view *v, int32_t level)
{
    (void)v;
    (void)level;
    return 0;
}
void dk_chooser_view_set_panel(dk_chooser_view *v, const char *const *texts, uint32_t n)
{
    (void)v;
    (void)texts;
    (void)n;
}
void dk_chooser_view_set_info(dk_chooser_view *v, const dk_chooser_lines *lines)
{
    (void)v;
    (void)lines;
}
void dk_chooser_view_draw(dk_chooser_view *v, const dk_canvas *c)
{
    (void)v;
    (void)c;
}
int32_t dk_chooser_view_input(dk_chooser_view *v, const dk_input_event *e)
{
    (void)v;
    (void)e;
    return 0;
}

int32_t dk_files_list(dk_files *f, uint32_t root, const char *path, dk_files_event_fn *notify,
                      void *arg)
{
    (void)f;
    (void)root;
    (void)path;
    (void)notify;
    (void)arg;
    return 1;
}
int32_t dk_files_poll(dk_files *f, uint32_t request, void *out, uint32_t cap)
{
    (void)f;
    (void)request;
    (void)out;
    (void)cap;
    return DK_FILES_END;
}
static int cancels;
int32_t dk_files_cancel(dk_files *f, uint32_t request)
{
    (void)f;
    (void)request;
    cancels++;
    return DK_OK;
}
int32_t dk_ui_message(dk_ui *ui, const char *title, const char *text)
{
    (void)ui;
    (void)title;
    (void)text;
    return DK_OK;
}

/* ---- the module ---- */

static int32_t done[4];
static int dones;

static void cell(void *arg, int32_t i, int32_t current, dk_chooser_cell *out)
{
    (void)arg;
    (void)i;
    (void)current;
    (void)out;
}
static int32_t fill(void *arg, int32_t slot, const char *path, uint32_t size)
{
    (void)arg;
    (void)path;
    (void)size;
    return slot;
}
static int32_t selectable(void *arg, int32_t slot)
{
    (void)arg;
    return slot < 8; /* slots 8 and up open the browser */
}
static void on_done(void *arg, int32_t slot)
{
    (void)arg;
    done[dones++] = slot;
}
static const dk_chooser_desc desc = {.title = "T",
                                     .count = 16,
                                     .cell = cell,
                                     .fill = fill,
                                     .selectable = selectable,
                                     .done = on_done};

static void start(void)
{
    memset(views, 0, sizeof views);
    opened = dones = cancels = 0;
    assert(dk_chooser_init((dk_files *)&views, (dk_ui *)&views) == DK_OK);
    assert(dk_chooser_open(&desc, -1) == DK_OK);
}
static void pick(uint32_t row)
{
    events[DK_CHOOSER_LEVEL_SLOTS]->picked(events[DK_CHOOSER_LEVEL_SLOTS]->arg, row);
}

static void test_done_waits_for_the_view_to_go(void)
{
    start();
    pick(3);
    assert(dones == 0);
    release(0);
    assert(dones == 1 && done[0] == 3);
}

static void test_fini_cancels_a_pending_done(void)
{
    start();
    pick(3);
    dk_chooser_fini();
    release(0);
    assert(dones == 0);
}

static void test_an_old_view_that_goes_after_a_new_one_opened(void)
{
    start();
    pick(3);
    assert(dk_chooser_open(&desc, -1) == DK_OK);
    release(0);
    assert(dones == 1 && done[0] == 3);
    /* the new view is still the open one: a pick closes it */
    pick(4);
    release(1);
    assert(dones == 2 && done[1] == 4);
}

static void test_a_second_close_keeps_the_first_result(void)
{
    start();
    pick(3);
    assert(dk_chooser_open(&desc, -1) == DK_OK);
    pick(4);
    release(0);
    release(1);
    assert(dones == 2 && done[0] == 3 && done[1] == 4);
}

static void test_the_system_closes_the_view(void)
{
    start();
    pick(9); /* the browser: a listing runs */
    gone(&views[0]);
    assert(cancels == 1 && dones == 0);
    assert(dk_chooser_open(&desc, -1) == DK_OK && opened == 2);
}

int main(void)
{
    test_done_waits_for_the_view_to_go();
    test_fini_cancels_a_pending_done();
    test_an_old_view_that_goes_after_a_new_one_opened();
    test_a_second_close_keeps_the_first_result();
    test_the_system_closes_the_view();
    return 0;
}
