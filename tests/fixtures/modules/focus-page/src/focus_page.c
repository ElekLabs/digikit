/* test/focus-page: a full-screen view whose parameter page is driven by dk_focus (<dk/ui/controls/focus.h>), the first user of the component, and a second view whose list is driven by dk_focus too.
 *
 * The list view (SETTINGS row FOCUS LIST): seven rows in two groups (two headers), drawn with `dk_focus_list_draw`. UP and DOWN move the cursor over the rows and skip the headers; YES picks.
 *
 * Six cells in two pages of four encoders: VOL a stock role (DK_ROW_ENCODER, module words), DENS a small number (DK_FEEL_STEPPED, 0 to 15), WAVE a choice of four (DK_FEEL_STEPPED), SYNC a switch (DK_FEEL_STEPPED), and
 * A and B, small numbers on the second page. The module owns the values: it writes the one a `DK_FOCUS_CELLS_CHANGED` names. The page draws through the package (`dk_param_row_draw`), and shows
 * the value of the cell turned last (`dk_focus_peeked_cell`, read in `draw`) in place of its label. A key the page does not take (PAGE, YES, NO) is the module's: it returns 0, so the view pool's defaults apply (NO closes).
 *
 *   0x0f  no body: report; reply, big-endian words: 0 view open (1/0), 4 draws, 8 to 28 the six values, 32 the cell shown as peeked by the last draw (-1 none), 36 the page the last draw showed,
 *         40 events the page took, 44 events it left to the module, 48 the last action it reported, 52 and 56 its two arguments, 60 the last key it left to the module (0 none),
 *         64 the cells' `dk_focus_add_cells` result (the component, or -1), 68 the list view open (1/0), 72 the list's draws, 76 the row the last draw showed in the block, 80 the last row picked (-1 none),
 *         84 the list's `dk_focus_add_list` result (the component, or -1), 88 the rows the last list draw reported
 *   (The number is a fixture command of sdk.toml [protocol.ranges] `ui_views_test`: the fixtures that use it are never loaded together.)
 */
#include <stdint.h>
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/platform/host.h>
#include <dk/platform/input_event.h>
#include <dk/platform/sub_canvas.h>
#include <dk/platform/ui.h>
#include <dk/ui/components/browser_list.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/controls/focus.h>

enum { CELLS = 6, PER_PAGE = 4, ROW_Y = 14 };

typedef struct spec {
    const char *label;
    int32_t min, max;
    int32_t start;
    uint32_t feel;
    uint32_t is_choice;
} spec;

static const spec specs[CELLS] = {
    {"VOL", 0, 127 * 256, 64 * 256, DK_ROW_ENCODER, 0},
    {"DENS", 0, 15, 8, DK_FEEL_STEPPED, 0},
    {"WAVE", 0, 3, 0, DK_FEEL_STEPPED, 1},
    {"SYNC", 0, 1, 0, DK_FEEL_STEPPED, 0},
    {"A", 0, 15, 0, DK_FEEL_STEPPED, 0},
    {"B", 0, 15, 0, DK_FEEL_STEPPED, 0},
};

static dk_ui *ui;
static dk_ui_view *view;
static dk_focus focus;
static volatile dk_component page = DK_FOCUS_NONE;
static volatile int32_t values[CELLS];
static volatile uint32_t draws, taken, left, last_action, last_key;
static volatile int32_t last_arg0, last_arg1, shown_peek = DK_FOCUS_NONE, shown_page;

static uint32_t cells_count(void *arg)
{
    (void)arg;
    return CELLS;
}

static void cells_cell(void *arg, uint32_t index, dk_cell *out)
{
    (void)arg;
    out->is_choice = specs[index].is_choice;
    out->min = specs[index].min;
    out->max = specs[index].max;
    out->value = values[index];
    out->feel = specs[index].feel;
}

static const dk_cells cells = {0, cells_count, cells_cell};

/* the list view: two groups of rows, a header over each */
enum { LIST_ROWS = 7 };

static dk_ui_view *list_view;
static dk_focus list_focus;
static volatile dk_component list = DK_FOCUS_NONE;
static dk_browser_item list_items[LIST_ROWS];
static volatile uint32_t list_draws, list_shown_rows;
static volatile int32_t list_block = -1, list_picked = -1;

static dk_browser_view list_rows(void)
{
    return dk_browser_view_make(list_items, LIST_ROWS);
}

static void put_number(char *out, int32_t n)
{
    char digits[11];
    int k = 0;
    if (n < 0) {
        *out++ = '-';
        n = -n;
    }
    do {
        digits[k++] = (char)('0' + n % 10);
        n /= 10;
    } while (n);
    while (k)
        *out++ = digits[--k];
    *out = 0;
}

static void draw(void *arg, const dk_canvas *c)
{
    (void)arg;
    int32_t peek = dk_focus_peeked_cell(&focus, page, CELLS);
    uint32_t first = dk_focus_cells_page(&focus, page, CELLS) * PER_PAGE;
    dk_param_cell row[PER_PAGE];
    char text[PER_PAGE][12];
    uint32_t n = 0;
    for (uint32_t i = first; i < CELLS && n < PER_PAGE; i++, n++) {
        int32_t shown = specs[i].feel == DK_ROW_ENCODER ? values[i] / 256 : values[i];
        put_number(text[n], shown);
        row[n] = dk_param_cell_make(specs[i].label, 0, values[i], specs[i].min, specs[i].max);
        row[n].value_text = text[n];
        row[n].selected = peek == (int32_t)i;
    }
    dk_sub_canvas box = dk_canvas_sub(c, 0, ROW_Y, (int32_t)c->width, DK_PARAM_ROW_H);
    dk_param_row_draw(&box.canvas, row, n, 0, 0);
    shown_peek = peek;
    shown_page = (int32_t)(first / PER_PAGE);
    draws++;
}

static void list_draw(void *arg, const dk_canvas *c)
{
    dk_browser_view rows = list_rows();
    (void)arg;
    list_shown_rows = dk_focus_list_draw(c, &list_focus, list, &rows, 0);
    list_block = (int32_t)dk_focus_list_selected(&list_focus, list, &rows);
    list_draws++;
}

static int32_t list_input(void *arg, const dk_input_event *e)
{
    dk_route r;
    dk_browser_view rows = list_rows();
    dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    (void)arg;
    dk_focus_route(&list_focus, e, &sources, &r);
    if (!r.handled)
        return 0; /* the view pool's defaults: NO closes the view */
    if (r.action == DK_FOCUS_LIST_PICKED)
        list_picked = r.arg0;
    if (r.action == DK_FOCUS_LIST_BACK)
        return 0; /* NO taken as a tap closes the view: it is the pool's default */
    return 1;
}

static void list_closed(void *arg)
{
    (void)arg;
    list_view = 0;
}

static const dk_ui_view_desc list_desc = {.size = sizeof(dk_ui_view_desc),
                                          .id = "focus-list",
                                          .draw = list_draw,
                                          .input = list_input,
                                          .closed = list_closed};

static void open_list(void *arg)
{
    (void)arg;
    list_view = dk_ui_view_open(ui, &list_desc);
    if (!list_view)
        return;
    dk_focus_init(&list_focus, list_view);
    list = dk_focus_add_list(&list_focus);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    dk_route r;
    (void)arg;
    dk_focus_sources sources = dk_focus_sources_make(&cells, 0);
    dk_focus_route(&focus, e, &sources, &r);
    if (!r.handled) {
        left++;
        if (e->kind == DK_INPUT_KEY && (e->flags & DK_INPUT_FLAG_DOWN))
            last_key = e->control;
        return e->kind ==
               DK_INPUT_ENCODER; /* a turn is always used; a key goes on to the pool's defaults */
    }
    taken++;
    last_action = r.action;
    last_arg0 = r.arg0;
    last_arg1 = r.arg1;
    if (r.action == DK_FOCUS_CELLS_CHANGED)
        values[r.arg0] = r.arg1;
    return 1;
}

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

static const dk_ui_view_desc desc = {.size = sizeof(dk_ui_view_desc),
                                     .id = "focus-page",
                                     .draw = draw,
                                     .input = input,
                                     .closed = closed};

static void open_view(void *arg)
{
    (void)arg;
    view = dk_ui_view_open(ui, &desc);
    if (!view)
        return;
    dk_focus_init(&focus, view);
    page = dk_focus_add_cells(&focus, DK_FOCUS_NO_PAGE_KEY, &cells);
}

static int32_t command(uint32_t cmd, uint32_t seq, const void *request, uint32_t len, void *reply)
{
    uint8_t *out = reply;
    (void)seq;
    (void)request;
    if (cmd != 0x0f || len != 0)
        return -50;
    dk_bytes_put32(out + 0, view != 0);
    dk_bytes_put32(out + 4, draws);
    for (uint32_t i = 0; i < CELLS; i++)
        dk_bytes_put32(out + 8 + 4 * i, (uint32_t)values[i]);
    dk_bytes_put32(out + 32, (uint32_t)shown_peek);
    dk_bytes_put32(out + 36, (uint32_t)shown_page);
    dk_bytes_put32(out + 40, taken);
    dk_bytes_put32(out + 44, left);
    dk_bytes_put32(out + 48, last_action);
    dk_bytes_put32(out + 52, (uint32_t)last_arg0);
    dk_bytes_put32(out + 56, (uint32_t)last_arg1);
    dk_bytes_put32(out + 60, last_key);
    dk_bytes_put32(out + 64, (uint32_t)page);
    dk_bytes_put32(out + 68, list_view != 0);
    dk_bytes_put32(out + 72, list_draws);
    dk_bytes_put32(out + 76, (uint32_t)list_block);
    dk_bytes_put32(out + 80, (uint32_t)list_picked);
    dk_bytes_put32(out + 84, (uint32_t)list);
    dk_bytes_put32(out + 88, list_shown_rows);
    return 92;
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    for (uint32_t i = 0; i < CELLS; i++)
        values[i] = specs[i].start;
    list_items[0] = dk_browser_item_header("DRUMS");
    list_items[1] = dk_browser_item_make("A", "KICK", 0, 0, 0);
    list_items[2] = dk_browser_item_make("B", "SNARE", 0, 0, 0);
    list_items[3] = dk_browser_item_make("C", "HAT", 0, 0, 0);
    list_items[4] = dk_browser_item_header("SYNTHS");
    list_items[5] = dk_browser_item_make("D", "BASS", 0, 0, 0);
    list_items[6] = dk_browser_item_make("E", "LEAD", 0, 0, 0);
    r = dk_ui_settings_row(ui, "FOCUS LIST", open_list, 0);
    if (r != DK_OK)
        return r;
    /* FOCUS PAGE stays the last row: the device test walks to the last row of SETTINGS (a stock menu item's title is not readable), so a row added later goes before it */
    r = dk_ui_settings_row(ui, "FOCUS PAGE", open_view, 0);
    if (r != DK_OK)
        return r;
    dk_host_register(0x0f, 1, command);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
