/* The driver of the picker's host test (picker.rs) over the real chooser screen (sdk/src/chooser/screen.c, built into picker_fake.c) and the real chooser view of the system package, on the fake view
   of browser_fake.c. The ps_* functions press keys as the device delivers them and read what the view shows: its state, the flow's rows and lines, and the recorded draw. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../../../../../../sdk/src/chooser/screen.h"

void bf_reset(void);
void bf_fail_open(int on);
void bf_defer_close(int on);
void bf_gone(void);
void bf_send(uint32_t control, uint32_t flags);
void bf_draw(void);
int bf_drew(const char *text);
void screen_reset(void);
dk_component
dk_focus_focused(dk_focus *focus); /* a verb of the package (focus_internal.h), not of a module */

#define ST dk_chooser_screen_state

void ps_reset(void)
{
    bf_reset();
    screen_reset();
}
void ps_refuse_open(int refuse)
{
    bf_fail_open(refuse);
}
void ps_defer_close(int on)
{
    bf_defer_close(on);
}
void ps_gone(void)
{
    bf_gone();
}

static int is_open(void)
{
    return dk_chooser_screen_is_open();
}
static dk_chooser_level *level(void)
{
    return &ST.lv[ST.shown];
}
static int focused(dk_component c)
{
    return dk_focus_focused(&level()->focus) == c;
}
static int info_shown(void)
{
    return is_open() && focused(level()->info);
}
static int panel_shown(void)
{
    return is_open() && focused(level()->panel);
}

static void press(uint32_t control)
{
    bf_send(control, DK_INPUT_FLAG_DOWN);
    bf_draw();
}
static void tap(uint32_t control)
{
    bf_send(control, DK_INPUT_FLAG_DOWN);
    bf_send(control, DK_INPUT_FLAG_TAP);
    bf_draw();
}
static void put_cursor(uint32_t row)
{
    dk_chooser_screen_select(ST.shown, row);
    bf_draw(); /* the select applies at the draw */
}

int ps_depth(void)
{
    return is_open() ? 1 + (ST.shown == DK_CHOOSER_LEVEL_BROWSER) + info_shown() : 0;
}
uint32_t ps_cursor(void)
{
    bf_draw();
    return dk_chooser_screen_selected(ST.shown);
}
const char *ps_title(void)
{
    return info_shown() ? "INFO" : ST.shown == DK_CHOOSER_LEVEL_BROWSER ? ST.folder : ST.title;
}
static uint32_t rows_now(void)
{
    const dk_chooser_rows *rows = level()->rows;
    return rows->count(rows->arg);
}
uint32_t ps_count(void)
{
    if (info_shown())
        return ST.info->count(ST.info->arg);
    if (panel_shown())
        return ST.panel_n;
    return is_open() ? rows_now() : 0;
}
/* The text of row `i` of what is on screen (the INFO lines, the panel, or a row as "left name right"); the empty text when the list has no row. */
void ps_row(uint32_t i, char *out, uint32_t cap)
{
    dk_chooser_cell cell;
    const dk_chooser_rows *rows;
    out[0] = 0;
    if (!is_open())
        return;
    if (info_shown()) {
        strncpy(out, ST.info->line(ST.info->arg, i), cap - 1);
        return;
    }
    if (panel_shown()) {
        strncpy(out, ST.panel_text[i], cap - 1);
        return;
    }
    rows = level()->rows;
    if (rows_now() == 0) {
        if (rows->empty)
            strncpy(out, rows->empty, cap - 1);
        return;
    }
    memset(&cell, 0, sizeof cell);
    rows->cell(rows->arg, i, &cell);
    /* "00 KICK808 S 1.2s": the number, '>' or a blank, the name, the tail */
    snprintf(out, cap, "%s%s%s%s%s", cell.left, strlen(cell.left) == 2 ? " " : "", cell.name,
             cell.right[0] ? " " : "", cell.right);
}
/* 1 when the frame the view draws now holds `text`. */
int ps_drawn(const char *text)
{
    bf_draw();
    return bf_drew(text);
}

void ps_press_yes(uint32_t row)
{
    if (!is_open() || panel_shown() || info_shown())
        return;
    put_cursor(row);
    tap(DK_KEY_YES);
}
void ps_press_right(uint32_t row)
{
    if (!is_open() || panel_shown() || info_shown())
        return;
    put_cursor(row);
    press(DK_KEY_RIGHT);
}
void ps_choose_panel_row(uint32_t item)
{
    if (!panel_shown())
        return;
    for (uint32_t i = 0; i < item; i++)
        tap(DK_KEY_DOWN);
    tap(DK_KEY_YES);
}
void ps_press_no(void)
{
    if (is_open())
        tap(DK_KEY_NO);
}
