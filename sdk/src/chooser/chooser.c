/* The chooser flow (sdk/include/dk/chooser/chooser.h, docs/design/ui-rules.md): a list of slots, a folder browser and a file INFO page. The flow owns the rows and what each key means; the screen (screen.h)
   shows them and owns the cursors, the windows, the side panel and the INFO page. The logic that needs no API (sort, text, paths) is in logic.c. Everything here runs in the UI task: the screen's events and
   the listing-notify callback, so the statics need no lock. The screen pulls `count` and `cells` each frame; nothing is pushed. */
#include <dk/chooser/chooser.h>
#include <dk/platform/files.h>
#include <dk/chooser/logic.h>
#include "screen.h"
#include <dk/core/path.h>
#include <dk/core/text.h>

enum { ST_IDLE, ST_READING, ST_DONE, ST_ERROR };

static dk_files *g_files;
static dk_ui *g_ui;
static const dk_chooser_desc *g_d;

static int g_cur;  /* the slot marked in the list; -1 none */
static int g_slot; /* the slot the browser loads into */
/* The browser of a slot that has a file starts in that file's folder (g_dir) with the cursor on it. g_seek is set from the open until that is settled: the folder is
   found (or the nearest one that lists), the cursor is put, or the user went back. g_focus is the file name the cursor goes to ("" when there is none). */
static int g_seek;
static char g_focus[DK_CHOOSER_NAME];
static char g_dir[DK_CHOOSER_PATH];  /* the folder shown, root-relative, "" is the root */
static char g_path[DK_CHOOSER_PATH]; /* scratch: a path to fill or show */
static dk_chooser_row g_rows[DK_CHOOSER_ROWS];
static uint8_t g_idx[DK_CHOOSER_ROWS]; /* g_rows in sort order */
static int g_n, g_more, g_state, g_err;
static int32_t g_ticket;
static dk_file_entry g_entry;

/* The side panel of the open list row: the actions the module added (a slot) or the browser's own two (SELECT, INFO). */
enum { PANEL_MAX = DK_CHOOSER_PANEL_ROWS };
struct dk_chooser_panel {
    uint32_t n;
    const char *label[PANEL_MAX];
    void (*fn[PANEL_MAX])(void *arg, int32_t slot);
    void *arg[PANEL_MAX];
    int32_t slot[PANEL_MAX];
};
static struct dk_chooser_panel g_panel;

static void relist(void);
static void settle(void);
static void on_notify(uint32_t client, uint32_t request, int32_t state, void *arg);

/* ---- leaving ---- */

static void stop_listing(void)
{
    if (g_state == ST_READING)
        dk_files_cancel(g_files, (uint32_t)g_ticket);
    g_state = ST_IDLE;
}

/* The whole flow ends: the screen closes, back on the page the flow started from. */
static void close_all(void)
{
    stop_listing();
    dk_chooser_screen_close(0, 0);
}

/* What the flow tells its module once the screen is gone: the result, or the text of an error. The pool closes a view that a key press asked to close when the key is released, so the module is told
   from the screen's `then`, with the page on top (the stock setter that `done` may call decides by the top view whether a held key makes a p-lock). */
static const dk_chooser_desc *g_end_d;
static int g_end_code;

static void told_done(void *arg)
{
    const dk_chooser_desc *d = g_end_d;
    (void)arg;
    g_end_d = 0;
    if (d && d->done)
        d->done(d->arg, g_end_code);
}

/* The file was loaded: the flow ends with `result` (the slot). */
static void finish(int result)
{
    stop_listing();
    g_end_d = g_d;
    g_end_code = result;
    dk_chooser_screen_close(told_done, 0);
}

/* An error closes the flow and shows its text in a message (the list title and the text); the message waits when a dialog is still closing. */
static void told_error(void *arg)
{
    char text[DK_UI_TOAST], num[12];
    const dk_chooser_desc *d = g_end_d;
    int code = g_end_code;
    (void)arg;
    g_end_d = 0;
    text[0] = 0;
    if (d && d->error_text)
        d->error_text(d->arg, code, text);
    if (!text[0]) {
        dk_text_utoa(num, (uint32_t)(code < 0 ? -code : code));
        dk_text_cat(text, DK_CHOOSER_TEXT + 1, "ERROR -", num);
    }
    dk_ui_message(g_ui, d ? d->title : "", text);
}

static void fail(int code)
{
    stop_listing();
    g_end_d = g_d;
    g_end_code = code;
    dk_chooser_screen_close(told_error, 0);
}

/* NO in the browser at the root: back to the slot list, on the slot it came from (the screen keeps that cursor). */
static void leave_browser(void)
{
    stop_listing();
    dk_chooser_screen_show(DK_CHOOSER_LEVEL_SLOTS);
}

/* The system closed the view (a page key): nothing is listed any more. */
static void on_closed(void *arg)
{
    (void)arg;
    stop_listing();
}

/* ---- the panel ---- */

void dk_chooser_panel_add(dk_chooser_panel *p, const char *label,
                          void (*fn)(void *arg, int32_t slot), void *arg, int32_t slot)
{
    if (!p || p->n >= PANEL_MAX)
        return;
    p->label[p->n] = label;
    p->fn[p->n] = fn;
    p->arg[p->n] = arg;
    p->slot[p->n] = slot;
    p->n++;
}

/* The screen shows the panel the flow made. */
static void show_panel(void)
{
    dk_chooser_screen_set_panel(g_panel.label, g_panel.n);
}

static void panel_action(void *arg, uint32_t row, uint32_t item)
{
    (void)arg;
    (void)row;
    if (item < g_panel.n && g_panel.fn[item])
        g_panel.fn[item](g_panel.arg[item], g_panel.slot[item]);
}

/* ---- the slot list ---- */

static uint32_t list_count(void *arg)
{
    (void)arg;
    return g_d ? (uint32_t)g_d->count : 0;
}

static void list_cells(void *arg, uint32_t first, uint32_t n, dk_chooser_cell *out)
{
    (void)arg;
    for (uint32_t k = 0; k < n && g_d; k++)
        g_d->cell(g_d->arg, (int32_t)(first + k), (int32_t)(first + k) == g_cur, &out[k]);
}

static void browse(int32_t slot);

/* YES on a slot: a slot that desc.selectable names is selected (the flow ends with it, nothing is loaded); another opens the browser for it. */
static void list_picked(void *arg, uint32_t row)
{
    (void)arg;
    if (!g_d || row >= (uint32_t)g_d->count)
        return;
    if (g_d->selectable && g_d->selectable(g_d->arg, (int32_t)row))
        finish((int)row);
    else
        browse((int32_t)row);
}

/* NO on the slot list ends the flow: nothing is picked. */
static void list_back(void *arg)
{
    (void)arg;
    close_all();
}

/* RIGHT on a slot row. */
static void list_panel(void *arg, uint32_t row)
{
    (void)arg;
    if (!g_d || !g_d->panel || row >= (uint32_t)g_d->count)
        return;
    g_panel.n = 0;
    g_d->panel(g_d->arg, (int32_t)row, &g_panel);
    show_panel();
}

static const dk_chooser_rows g_list_rows = {sizeof(dk_chooser_rows), list_count, list_cells, 0, 0};
static const dk_chooser_events g_list_events = {
    sizeof(dk_chooser_events), list_picked, list_back, list_panel, panel_action, 0, on_closed, 0};

/* ---- the folder browser ---- */

/* The folder bar: "/" and the folder. */
static void folder_text(void)
{
    char text[DK_CHOOSER_TEXT + 1];
    dk_text_cat(text, sizeof text, "/", g_dir);
    dk_chooser_screen_set_folder(text);
}

static void relist(void)
{
    stop_listing();
    g_n = g_more = 0;
    g_state = ST_READING;
    folder_text();
    g_ticket = dk_files_list(g_files, g_d->root, g_dir, on_notify, 0);
    if (g_ticket <= 0) {
        g_state = ST_ERROR;
        g_err = g_ticket < 0 ? g_ticket : -48;
    }
}

static void add_entry(void)
{
    const char *leaf = dk_path_leaf((const char *)g_entry.path);
    dk_chooser_row r;
    int i, full;
    if ((g_entry.kind != DK_FILE_FILE && g_entry.kind != DK_FILE_DIRECTORY) || !leaf[0])
        return;
    if (dk_text_len(leaf) >=
        DK_CHOOSER_NAME) { /* a name that does not fit is not shown; it counts as hidden */
        g_more++;
        return;
    }
    for (i = 0; leaf[i]; i++)
        r.name[i] = leaf[i];
    for (; i < DK_CHOOSER_NAME; i++)
        r.name[i] = 0;
    r.dir = g_entry.kind == DK_FILE_DIRECTORY;
    r.size = (g_entry.flags & DK_FILE_SIZE_VALID) && !r.dir ? g_entry.size_bytes : 0;
    full = g_n == DK_CHOOSER_ROWS;
    if (!dk_chooser_row_insert(g_rows, g_idx, &g_n, DK_CHOOSER_ROWS, &r) || full)
        g_more++; /* one row is left out, this one or the last of the order */
}

/* The start of a browser is over: the user left the folder, or the cursor was put. Every way out of the folder (NO, the ".." row) ends it here. */
static void seek_end(void)
{
    g_seek = 0;
    g_focus[0] = 0;
}

/* The start of a browser is settled once its listing is complete (or failed). A folder that is gone (dk_chooser_dir_gone: the listing ended in not found) moves the browser up to its parent, again and
   again, until a folder lists or the root is reached; then the cursor goes to the file by name, when it is in the listing (otherwise it stays on the first row). The screen applies the row at its next draw,
   when `count` is the count of the finished listing, and keeps it in range. */
static void settle(void)
{
    while (g_seek && g_state != ST_READING) {
        if (g_state == ST_ERROR && dk_chooser_dir_gone(g_err) && dk_path_parent(g_dir)) {
            g_focus[0] = 0;
            relist();
            continue;
        }
        if (g_state == ST_DONE) {
            int at = dk_chooser_row_find(g_rows, g_idx, g_n, g_focus);
            if (at >= 0)
                dk_chooser_screen_select(DK_CHOOSER_LEVEL_BROWSER, (uint32_t)at + 1);
        }
        seek_end();
    }
}

/* The listing is ready: poll until pending. Rows are kept in sort order as they come; the screen shows them once the listing ends. */
static void on_notify(uint32_t client, uint32_t request, int32_t state, void *arg)
{
    (void)client;
    (void)state;
    (void)arg;
    if ((int32_t)request != g_ticket || g_state != ST_READING)
        return;
    for (;;) {
        int32_t rc = dk_files_poll(g_files, request, &g_entry, sizeof g_entry);
        if (rc == DK_FILES_ROW) {
            add_entry();
            continue;
        }
        if (rc == DK_FILES_END)
            g_state = ST_DONE;
        else if (rc < 0) {
            g_state = ST_ERROR;
            g_err = rc;
        }
        break;
    }
    if (g_state == ST_READING)
        return;
    settle();
}

/* The rows of the browser, the flow's: row 0 is "..", then what the state gives (the files, or one status row), then "+N MORE". Nothing shows until the listing ends: the count is 0 while it reads. */
static uint32_t browser_count(void *arg)
{
    (void)arg;
    if (g_state == ST_DONE)
        return 1u + (g_n ? (uint32_t)g_n : 1u) + (g_more ? 1u : 0u);
    if (g_state == ST_ERROR)
        return 2;
    return 0;
}

static void text_cell(dk_chooser_cell *out, const char *name)
{
    out->left[0] = out->right[0] = 0;
    dk_text_trunc(out->name, name, DK_CHOOSER_NAME - 1);
}

static void browser_cells(void *arg, uint32_t first, uint32_t n, dk_chooser_cell *out)
{
    (void)arg;
    for (uint32_t k = 0; k < n; k++) {
        uint32_t i = first + k;
        dk_chooser_cell *c = &out[k];
        if (i == 0) {
            char dir[DK_CHOOSER_TEXT + 1];
            text_cell(c, "..");
            dk_text_cat(dir, sizeof dir, "/", g_dir);
            dk_text_trunc(c->right, dir, sizeof c->right - 1);
        } else if (g_state == ST_ERROR) {
            char num[12], text[DK_CHOOSER_TEXT + 1];
            dk_text_utoa(num, (uint32_t)(g_err < 0 ? -g_err : g_err));
            dk_text_cat(text, sizeof text, "LIST ERROR -", num);
            text_cell(c, text);
        } else if (g_n == 0 && i == 1) {
            text_cell(c, "NO SAMPLES HERE");
        } else if (i <= (uint32_t)g_n) {
            const dk_chooser_row *r = &g_rows[g_idx[i - 1]];
            if (r->dir) {
                char text[DK_CHOOSER_NAME + 2];
                dk_text_cat(text, sizeof text, "> ", r->name);
                text_cell(c, text);
            } else {
                text_cell(c, r->name);
                if (r->size)
                    dk_text_size(c->right, r->size);
            }
        } else {
            char num[12], text[DK_CHOOSER_TEXT + 1], tmp[DK_CHOOSER_TEXT + 1];
            dk_text_utoa(num, (uint32_t)g_more);
            dk_text_cat(tmp, sizeof tmp, "+", num);
            dk_text_cat(text, sizeof text, tmp, " MORE");
            text_cell(c, text);
        }
    }
}

static dk_chooser_rows g_browser_rows = {sizeof(dk_chooser_rows), browser_count, browser_cells, 0,
                                         0};

/* The text shown while the browser has no rows: the listing is still running. */
static void browser_status(void)
{
    g_browser_rows.empty = g_state == ST_READING && !g_seek ? "READING..." : 0;
}

/* NO and the ".." row: up one folder, or out of the browser at the root. */
static void back_browser(void *arg)
{
    (void)arg;
    seek_end();
    if (dk_path_parent(g_dir)) {
        relist();
        browser_status();
        dk_chooser_screen_select(DK_CHOOSER_LEVEL_BROWSER, 0);
    } else
        leave_browser();
}

/* YES on a file: the module loads it into the slot. A result finishes the flow (the screen closes, done gets the slot); an error closes the flow and
   shows its text on the page. */
static void select_file(int at)
{
    int rc;
    if (dk_path_join(g_path, sizeof g_path, g_dir, g_rows[g_idx[at]].name) == 0)
        rc = DK_CHOOSER_E_PATH;
    else
        rc = g_d->fill(g_d->arg, g_slot, g_path, g_rows[g_idx[at]].size);
    if (rc < 0)
        fail(rc);
    else
        finish(rc);
}

static void enter_folder(int at)
{
    int i;
    if (dk_path_join(g_path, sizeof g_path, g_dir, g_rows[g_idx[at]].name) == 0) {
        g_state = ST_ERROR;
        g_err = DK_CHOOSER_E_PATH;
    } else {
        for (i = 0; g_path[i]; i++)
            g_dir[i] = g_path[i];
        g_dir[i] = 0;
        relist();
    }
    browser_status();
    dk_chooser_screen_select(DK_CHOOSER_LEVEL_BROWSER, 0);
}

static void browser_picked(void *arg, uint32_t row)
{
    int at = (int)row - 1;
    (void)arg;
    if (row == 0) {
        back_browser(0);
        return;
    }
    if (g_state != ST_DONE || at < 0 || at >= g_n)
        return;
    if (g_rows[g_idx[at]].dir)
        enter_folder(at);
    else
        select_file(at);
}

/* FUNC with RIGHT enters the folder under the cursor, FUNC with LEFT goes up (the stock sample browser). */
static void browser_walk(void *arg, int32_t direction)
{
    uint32_t row = dk_chooser_screen_selected(DK_CHOOSER_LEVEL_BROWSER);
    (void)arg;
    if (direction < 0)
        back_browser(0);
    else if (g_state == ST_DONE && row >= 1 && row <= (uint32_t)g_n && g_rows[g_idx[row - 1]].dir)
        enter_folder((int)row - 1);
}

/* The INFO lines of a file: its name, its path and its size, pulled at every draw of the page. */
static int g_info_at;

static uint32_t file_info_count(void *arg)
{
    (void)arg;
    return g_info_at >= 0 && g_info_at < g_n ? (g_rows[g_idx[g_info_at]].size ? 3u : 2u) : 0u;
}

static const char *file_info_line(void *arg, uint32_t i)
{
    static char size[DK_CHOOSER_TEXT + 12];
    const dk_chooser_row *r = &g_rows[g_idx[g_info_at]];
    char num[12];
    (void)arg;
    if (i == 0)
        return r->name;
    if (i == 1)
        return dk_path_join(g_path, sizeof g_path, g_dir, r->name) ? g_path : "";
    dk_text_utoa(num, r->size);
    dk_text_cat(size, sizeof size, "SIZE ", num);
    dk_text_cat(size, sizeof size, size, " BYTES");
    return size;
}

static const dk_chooser_lines g_file_info = {sizeof(dk_chooser_lines), file_info_count,
                                             file_info_line, 0};

static void file_info(void *arg, int32_t at)
{
    (void)arg;
    g_info_at = at;
    dk_chooser_screen_set_info(&g_file_info);
}

static void file_select(void *arg, int32_t at)
{
    (void)arg;
    select_file(at);
}

/* RIGHT on a listed file: row 0 is "..", the files are rows 1 to g_n. */
static void browser_panel(void *arg, uint32_t row)
{
    (void)arg;
    if (g_state != ST_DONE || row < 1 || row > (uint32_t)g_n || g_rows[g_idx[row - 1]].dir)
        return;
    g_panel.n = 0;
    dk_chooser_panel_add(&g_panel, "SELECT", file_select, 0, (int32_t)row - 1);
    dk_chooser_panel_add(&g_panel, "INFO", file_info, 0, (int32_t)row - 1);
    show_panel();
}

static const dk_chooser_events g_browser_events = {sizeof(dk_chooser_events),
                                                   browser_picked,
                                                   back_browser,
                                                   browser_panel,
                                                   panel_action,
                                                   browser_walk,
                                                   on_closed,
                                                   0};

/* The browser for `slot`. A slot with a stored file (desc.start) opens in the file's folder, the cursor on the file once the listing is complete; any other slot opens
   in the folder the browser was last in (the root at first). */
static void browse(int32_t slot)
{
    const char *p = g_d->start ? g_d->start(g_d->arg, slot) : 0;
    g_slot = slot;
    seek_end();
    if (p && p[0] && dk_chooser_split(p, g_dir, sizeof g_dir, g_focus, sizeof g_focus))
        g_seek = 1;
    dk_chooser_screen_select(DK_CHOOSER_LEVEL_BROWSER, 0);
    relist();
    if (g_state != ST_READING)
        settle();
    browser_status();
    dk_chooser_screen_show(DK_CHOOSER_LEVEL_BROWSER);
}

/* ---- the module's calls ---- */

int32_t dk_chooser_init(dk_files *files, dk_ui *ui)
{
    g_files = 0;
    g_ui = 0;
    g_d = 0;
    if (!files || !ui)
        return DK_E_MISSING;
    g_files = files;
    g_ui = ui;
    return DK_OK;
}

int32_t dk_chooser_open(const dk_chooser_desc *d, int32_t current)
{
    int32_t rc;
    if (!g_files || !g_ui)
        return DK_E_STATE;
    if (!d || !d->cell || !d->fill)
        return DK_E_CONTRACT;
    g_d = d;
    g_cur = current;
    stop_listing();
    g_n = g_more = 0;
    g_state = ST_IDLE;
    seek_end();
    rc = dk_chooser_screen_open(g_ui, d->title);
    if (rc != DK_OK)
        return rc;
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_SLOTS, &g_list_rows, &g_list_events);
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_BROWSER, &g_browser_rows, &g_browser_events);
    browser_status();
    dk_chooser_screen_show(DK_CHOOSER_LEVEL_SLOTS);
    dk_chooser_screen_select(DK_CHOOSER_LEVEL_SLOTS,
                             current >= 0 && current < d->count ? (uint32_t)current : 0);
    return DK_OK;
}

void dk_chooser_browse(int32_t slot)
{
    if (g_d && dk_chooser_screen_is_open() && slot >= 0 && slot < g_d->count)
        browse(slot);
}

void dk_chooser_info(const dk_chooser_lines *lines)
{
    dk_chooser_screen_set_info(lines);
}

void dk_chooser_fini(void)
{
    if (g_files)
        stop_listing();
    dk_chooser_screen_close(0, 0);
    g_n = g_more = 0;
    g_state = ST_IDLE;
    seek_end();
    g_files = 0;
    g_ui = 0;
    g_d = 0;
}
