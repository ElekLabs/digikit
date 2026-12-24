/* A fake of the chooser screen (sdk/src/chooser/screen.h) for the host test of the picker (picker_fake.c, picker.rs). It stands for the real screen the way the contract needs it: it
   pulls `count` and `cells` as the screen does (rows by index, never a pushed table), keeps one cursor per level and clamps it to the rows there are NOW (so a state change shows at the
   next pull and a row that does not exist gives the last one), applies `select` at the next pull, and reports the keys to the flow's events as the real screen does. The tests press keys
   through the ps_* functions (the Rust side wraps them as press_yes, press_right and the like). The real screen is proved by its stories and the device seams. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../../../../../../sdk/src/chooser/screen.h"

dk_chooser_view
    dk_chooser_screen_state; /* only its address is used: the fake keeps its own state */

static struct {
    int open, shown, closed_by_close;
    const dk_chooser_rows *rows[DK_CHOOSER_LEVELS];
    const dk_chooser_events *ev[DK_CHOOSER_LEVELS];
    uint32_t cursor[DK_CHOOSER_LEVELS];
    int has_pending[DK_CHOOSER_LEVELS];
    uint32_t pending[DK_CHOOSER_LEVELS];
    char title[64], folder[64];
    char panel[DK_CHOOSER_PANEL_ROWS][DK_CHOOSER_PANEL_TEXT];
    uint32_t panel_n;
    int panel_open;
    const dk_chooser_lines *info;
    int info_open;
    int pulls, cell_calls;
} F;

static int refuse_open; /* the view pool has no room: the open is refused */
/* The pool closes a view that a key press asked to close when the key is released: with `defer_close` the `then` of a close waits for `ps_gone`, as the real screen's does. */
static int defer_close;
static dk_chooser_screen_then *pending_then;
static const void *pending_arg;
static int32_t pending_result;

void ps_reset(void)
{
    defer_close = 0;
    pending_then = 0;
    memset(&F, 0, sizeof F);
    refuse_open = 0;
}
void ps_refuse_open(int refuse)
{
    refuse_open = refuse;
}

/* the rows of `level` now, the cursor settled against them (the pending select applied first) */
static uint32_t pull(int level)
{
    uint32_t n = F.rows[level] ? F.rows[level]->count(F.rows[level]->arg) : 0;
    F.pulls++;
    if (F.has_pending[level]) {
        F.cursor[level] = F.pending[level];
        F.has_pending[level] = 0;
    }
    if (n == 0)
        F.cursor[level] = 0;
    else if (F.cursor[level] >= n)
        F.cursor[level] = n - 1;
    return n;
}

int32_t dk_chooser_screen_open(dk_ui *ui, const char *title, void (*system_closed)(void))
{
    (void)system_closed;
    (void)ui;
    if (F.open)
        return DK_OK;
    if (refuse_open)
        return DK_E_NOMEM;
    memset(&F, 0, sizeof F);
    F.open = 1;
    strncpy(F.title, title ? title : "", sizeof F.title - 1);
    return DK_OK;
}
void dk_chooser_screen_close(dk_chooser_screen_then *then, const void *arg, int32_t result)
{
    if (!F.open) {
        if (then)
            then(arg, result);
        return;
    }
    F.open = 0;
    F.closed_by_close++;
    if (defer_close) {
        pending_then = then;
        pending_arg = arg;
        pending_result = result;
    } else if (then)
        then(arg, result);
}
void dk_chooser_screen_fini(void)
{
    pending_then = 0;
    dk_chooser_screen_close(0, 0, 0);
    pending_then = 0;
}
void ps_defer_close(int on)
{
    defer_close = on;
}
/* The view is gone: the `then` of the close runs. */
void ps_gone(void)
{
    dk_chooser_screen_then *then = pending_then;
    pending_then = 0;
    if (then)
        then(pending_arg, pending_result);
}
int32_t dk_chooser_screen_is_open(void)
{
    return F.open;
}
void dk_chooser_view_set_level(dk_chooser_view *v, int32_t level, const dk_chooser_rows *rows,
                               const dk_chooser_events *events)
{
    (void)v;
    F.rows[level] = rows;
    F.ev[level] = events;
}
void dk_chooser_view_show(dk_chooser_view *v, int32_t level)
{
    (void)v;
    F.shown = level;
    F.panel_open = F.info_open = 0;
}
void dk_chooser_view_set_folder(dk_chooser_view *v, const char *text)
{
    (void)v;
    strncpy(F.folder, text, sizeof F.folder - 1);
}
void dk_chooser_view_select(dk_chooser_view *v, int32_t level, uint32_t row)
{
    (void)v;
    F.pending[level] = row;
    F.has_pending[level] = 1;
}
uint32_t dk_chooser_view_selected(dk_chooser_view *v, int32_t level)
{
    (void)v;
    pull(level);
    return F.cursor[level];
}
void dk_chooser_view_set_panel(dk_chooser_view *v, const char *const *texts, uint32_t n)
{
    (void)v;
    F.panel_n = 0;
    for (uint32_t i = 0; i < n && i < DK_CHOOSER_PANEL_ROWS; i++) {
        strncpy(F.panel[i], texts[i], DK_CHOOSER_PANEL_TEXT - 1);
        F.panel[i][DK_CHOOSER_PANEL_TEXT - 1] = 0;
        F.panel_n++;
    }
}
void dk_chooser_view_set_info(dk_chooser_view *v, const dk_chooser_lines *lines)
{
    (void)v;
    F.info = lines;
    F.info_open = 1;
}

/* ---- the driver: the keys the tests press ---- */

int ps_depth(void)
{
    return F.open ? 1 + (F.shown == DK_CHOOSER_LEVEL_BROWSER) + F.info_open : 0;
}
uint32_t ps_cursor(void)
{
    pull(F.shown);
    return F.cursor[F.shown];
}
const char *ps_title(void)
{
    return F.info_open ? "INFO" : F.shown == DK_CHOOSER_LEVEL_BROWSER ? F.folder : F.title;
}
uint32_t ps_count(void)
{
    if (F.info_open)
        return F.info->count(F.info->arg);
    if (F.panel_open)
        return F.panel_n;
    return pull(F.shown);
}
/* The text of row `i` of what is on screen (the INFO lines, the panel, or a row as "left name right"); the empty text when the list has no row. */
void ps_row(uint32_t i, char *out, uint32_t cap)
{
    dk_chooser_cell cell;
    out[0] = 0;
    if (F.info_open) {
        strncpy(out, F.info->line(F.info->arg, i), cap - 1);
        return;
    }
    if (F.panel_open) {
        strncpy(out, F.panel[i], cap - 1);
        return;
    }
    if (pull(F.shown) == 0) {
        if (F.rows[F.shown] && F.rows[F.shown]->empty)
            strncpy(out, F.rows[F.shown]->empty, cap - 1);
        return;
    }
    memset(&cell, 0, sizeof cell);
    F.cell_calls++;
    F.rows[F.shown]->cells(F.rows[F.shown]->arg, i, 1, &cell);
    /* "00 KICK808 S 1.2s": the number, '>' or a blank, the name, the tail */
    snprintf(out, cap, "%s%s%s%s%s", cell.left, strlen(cell.left) == 2 ? " " : "", cell.name,
             cell.right[0] ? " " : "", cell.right);
}
int ps_cells_pulled(void)
{
    return F.cell_calls;
}
int ps_closed_by_close(void)
{
    return F.closed_by_close;
}

static void put_cursor(uint32_t row)
{
    F.pending[F.shown] = row;
    F.has_pending[F.shown] = 1;
    pull(F.shown);
}
void ps_press_yes(uint32_t row)
{
    const dk_chooser_events *ev = F.ev[F.shown];
    int level = F.shown;
    if (F.panel_open || F.info_open)
        return;
    put_cursor(row);
    if (ev && ev->picked && pull(level) > 0)
        ev->picked(ev->arg, F.cursor[level]);
}
void ps_press_right(uint32_t row)
{
    const dk_chooser_events *ev = F.ev[F.shown];
    if (F.panel_open || F.info_open)
        return;
    put_cursor(row);
    F.panel_n = 0;
    if (ev && ev->panel_open && pull(F.shown) > 0)
        ev->panel_open(ev->arg, F.cursor[F.shown]);
    F.panel_open = F.panel_n > 0;
}
void ps_choose_panel_row(uint32_t item)
{
    const dk_chooser_events *ev = F.ev[F.shown];
    uint32_t row = F.cursor[F.shown];
    if (!F.panel_open)
        return;
    F.panel_open = 0;
    if (ev && ev->action)
        ev->action(ev->arg, row, item);
}
void ps_press_no(void)
{
    const dk_chooser_events *ev = F.ev[F.shown];
    if (F.info_open) {
        F.info_open = 0;
        return;
    }
    if (F.panel_open) {
        F.panel_open = 0;
        return;
    }
    if (ev && ev->back)
        ev->back(ev->arg);
}
