/* The chooser view of the system package (runtime/apps/ui-components/focus/chooser_view.c) over the real focus glue (c_seam.rs): the size rule, the refusals, the key routing and the INFO text. The draws
   are stubs: what they draw is the stories' business. `chooser_view_c_run` returns 0, or the number of the first check that failed. */
#include "../../../../apps/ui-components/focus/chooser_view.c"
#include <signal.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

/* the draws of the package that the view calls */
void dk_canvas_sub_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                        int32_t w, int32_t h)
{
    (void)x;
    (void)y;
    (void)w;
    (void)h;
    memset(out, 0, sizeof *out);
    out->canvas = *parent;
}
void dk_title_bar_draw(const dk_canvas *c, const char *text, const dk_title_bar_style *style)
{
    (void)c;
    (void)text;
    (void)style;
}
uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const struct dk_browser_view *rows,
                            const struct dk_browser_list_style *style)
{
    (void)c;
    (void)focus;
    (void)list;
    (void)rows;
    (void)style;
    return 0;
}
uint32_t dk_focus_list_draw_plain(const dk_canvas *c, dk_focus *focus, dk_component list,
                                  const struct dk_browser_view *rows,
                                  const struct dk_browser_list_style *style)
{
    return dk_focus_list_draw(c, focus, list, rows, style);
}
uint32_t dk_focus_panel_draw(const dk_canvas *c, dk_focus *focus, dk_component panel, uint32_t side,
                             const char *const *items, uint32_t count, const void *style)
{
    (void)c;
    (void)focus;
    (void)panel;
    (void)side;
    (void)items;
    (void)count;
    (void)style;
    return 0;
}
static int page_draws;
static uint32_t page_count_seen;
static int page_line_is_flows;
static uint32_t info_n = 1;
static const char *info_line(void *arg, uint32_t i);
uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const struct dk_page_lines *lines)
{
    (void)c;
    (void)focus;
    (void)scroll;
    page_draws++;
    page_count_seen = lines->count(
        lines
            ->arg); /* a page draw asks for `count` itself: the view hands over the flow's functions, not a copy of its lines */
    page_line_is_flows = lines->line == info_line;
    return 0;
}

static struct {
    int picked, backed, panel_opened, action_row, action_item;
    uint32_t picked_row;
} seen;

static uint32_t rows_count(void *arg)
{
    (void)arg;
    return 3;
}
static void rows_cell(void *arg, uint32_t row, dk_chooser_cell *out)
{
    (void)arg;
    out->name[0] = (char)('A' + row);
}
static void on_picked(void *arg, uint32_t row)
{
    (void)arg;
    seen.picked++;
    seen.picked_row = row;
}
static void on_back(void *arg)
{
    (void)arg;
    seen.backed++;
}
static const char *const panel_texts[2] = {"ONE", "TWO"};
static void on_panel_open(void *arg, uint32_t row)
{
    (void)arg;
    (void)row;
    seen.panel_opened++;
    dk_chooser_view_set_panel((dk_chooser_view *)arg, panel_texts, 2);
}
static void on_action(void *arg, uint32_t row, uint32_t item)
{
    (void)arg;
    seen.action_row = (int)row;
    seen.action_item = (int)item;
}

static uint32_t info_count(void *arg)
{
    (void)arg;
    return info_n;
}
static const char *info_line(void *arg, uint32_t i)
{
    static char path[300];
    (void)arg;
    (void)i;
    memset(path, 'X', sizeof path - 1); /* longer than any budget a buffer could have had */
    return path;
}
static const dk_chooser_lines info = {sizeof(dk_chooser_lines), info_count, info_line, 0};
static const dk_chooser_lines small_info = {DK_CHOOSER_LINES_SIZE_V1 - 1, info_count, info_line, 0};

/* A struct below its first version is refused loudly: an abort in a hosted build (dk_ui_style_load), so each refusal runs in a child. 1 when the child aborted. */
static int refused_rows(dk_chooser_view *v, const dk_chooser_rows *rows)
{
    int status = 0;
    pid_t child = fork();
    if (child == 0) {
        dk_chooser_view_set_level(v, DK_CHOOSER_LEVEL_SLOTS, rows, 0);
        _exit(0);
    }
    return waitpid(child, &status, 0) == child && WIFSIGNALED(status) &&
           WTERMSIG(status) == SIGABRT;
}
static int refused_lines(dk_chooser_view *v, const dk_chooser_lines *lines)
{
    int status = 0;
    pid_t child = fork();
    if (child == 0) {
        dk_chooser_view_set_info(v, lines);
        _exit(0);
    }
    return waitpid(child, &status, 0) == child && WIFSIGNALED(status) &&
           WTERMSIG(status) == SIGABRT;
}

static dk_input_event key(uint32_t control, uint32_t flags)
{
    dk_input_event e = {.kind = DK_INPUT_KEY, .control = control, .flags = flags};
    return e;
}
static int32_t tap(dk_chooser_view *v, uint32_t control)
{
    dk_input_event down = key(control, DK_INPUT_FLAG_DOWN), up = key(control, DK_INPUT_FLAG_TAP);
    int32_t used = dk_chooser_view_input(v, &down);
    used |= dk_chooser_view_input(v, &up);
    return used;
}

#define CHECK(n, cond)                                                                             \
    do {                                                                                           \
        if (!(cond))                                                                               \
            return (n);                                                                            \
    } while (0)

int chooser_view_c_run(void)
{
    static union {
        dk_chooser_view v;
        uint8_t block[sizeof(dk_chooser_view) + 64];
    } slot;
    dk_chooser_view *v = &slot.v;
    dk_chooser_rows rows = {sizeof(dk_chooser_rows), rows_count, rows_cell, 0, 0};
    dk_chooser_rows small_rows = {DK_CHOOSER_ROWS_SIZE_V1 - 1, rows_count, rows_cell, 0, 0};
    /* a flow built against a later header: the fields the package does not know are left alone */
    static struct {
        dk_chooser_rows rows;
        void *later[2];
    } bigger = {{sizeof bigger, rows_count, rows_cell, 0, 0}, {0, 0}};
    dk_chooser_events ev = {
        sizeof(dk_chooser_events), on_picked, on_back, on_panel_open, on_action, 0, v};
    memset(&slot, 0, sizeof slot);
    /* a header smaller than the runtime's state is refused before anything is written, and every verb then does nothing */
    memset(slot.block, 0xA5, sizeof slot.block);
    v->size = 0; /* what a module's zeroed statics hold before an attach */
    CHECK(1, dk_chooser_view_attach_sized(v, 0, "T", (uint32_t)sizeof *v - 8) == DK_E_CONTRACT);
    CHECK(2, slot.block[sizeof *v - 1] == 0xA5 && v->size == 0);
    CHECK(3, dk_chooser_view_input(v, &(dk_input_event){.kind = DK_INPUT_KEY}) == 0);
    CHECK(4, dk_chooser_view_selected(v, 0) == 0);
    /* a header bigger than the state is cleared to its own size and kept */
    memset(&slot, 0xA5, sizeof slot);
    CHECK(5, dk_chooser_view_attach_sized(v, 0, "T", (uint32_t)sizeof slot) == DK_OK);
    CHECK(6, v->size == sizeof slot && slot.block[sizeof slot - 1] == 0);
    memset(&slot, 0, sizeof slot);
    CHECK(7, dk_chooser_view_attach(v, 0, "T") == DK_OK && v->size == sizeof *v);
    /* a row source smaller than the first version is refused */
    CHECK(8, refused_rows(v, &small_rows));
    dk_chooser_view_set_level(v, DK_CHOOSER_LEVEL_SLOTS, &bigger.rows, &ev);
    dk_chooser_view_show(v, DK_CHOOSER_LEVEL_SLOTS);
    CHECK(21, dk_chooser_view_selected(v, DK_CHOOSER_LEVEL_SLOTS) == 0 &&
                  v->lv[DK_CHOOSER_LEVEL_SLOTS].rows == &bigger.rows);
    dk_chooser_view_set_level(v, DK_CHOOSER_LEVEL_SLOTS, &rows, &ev);
    dk_chooser_view_show(v, DK_CHOOSER_LEVEL_SLOTS);
    /* DOWN then YES picks row 1; NO calls back */
    CHECK(9, tap(v, DK_KEY_DOWN) == 1);
    CHECK(10, tap(v, DK_KEY_YES) == 1 && seen.picked == 1 && seen.picked_row == 1);
    CHECK(11, tap(v, DK_KEY_NO) == 1 && seen.backed == 1);
    /* RIGHT asks the flow for a panel, YES on its row reports it and closes it, NO closes the panel only */
    {
        dk_input_event right = key(DK_KEY_RIGHT, DK_INPUT_FLAG_DOWN);
        ev.arg = v;
        CHECK(12, dk_chooser_view_input(v, &right) == 1 && seen.panel_opened == 1);
    }
    CHECK(13, tap(v, DK_KEY_DOWN) == 1 && tap(v, DK_KEY_YES) == 1);
    CHECK(14, seen.action_row == 1 && seen.action_item == 1);
    CHECK(15, dk_focus_focused(&v->lv[0].focus) == v->lv[0].list);
    /* the INFO page: its lines are the flow's and pulled, whatever their size; NO closes it */
    dk_chooser_view_set_info(v, &info);
    CHECK(16, dk_focus_focused(&v->lv[0].focus) == v->lv[0].info);
    /* every draw of the page reaches the flow's own `count` and `line`, so a count that changes between draws shows at the next one */
    {
        dk_canvas canvas;
        memset(&canvas, 0, sizeof canvas);
        canvas.width = 128;
        canvas.height = 64;
        dk_chooser_view_draw(v, &canvas);
        CHECK(19, page_draws == 1 && page_count_seen == 1 && page_line_is_flows);
        info_n = 3;
        dk_chooser_view_draw(v, &canvas);
        CHECK(20, page_draws == 2 && page_count_seen == 3);
    }
    CHECK(17, tap(v, DK_KEY_NO) == 1 && dk_focus_focused(&v->lv[0].focus) == v->lv[0].list);
    /* lines that are smaller than the first version are refused: the page stays shut */
    CHECK(18, refused_lines(v, &small_info));
    return 0;
}
