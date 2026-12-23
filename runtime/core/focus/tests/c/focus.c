/* The C side of dk_focus over the host glue: the header's own types and prototypes, called as a module calls them. `focus_c_run` returns 0, or the number of the first check that failed.
   The host (tests/c_seam.rs) provides the clock and counts the refusals. On a 64-bit host the Rust `Focus` is larger than DK_FOCUS_WORDS words, so the state sits in a bigger block. */
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>
#include <stdint.h>
#include <string.h>

void test_set_now(uint32_t blocks);
/* the package-internal verbs (the draws of the package call them; they are no imports): runtime/apps/ui-components/src/ui_components.h */
uint32_t dk_focus_panel_top(dk_focus *focus, dk_component panel);
uint32_t dk_focus_panel_selected(dk_focus *focus, dk_component panel);
void dk_focus_panel_shown(dk_focus *focus, dk_component panel, uint32_t rows);
uint32_t dk_focus_scroll_top(dk_focus *focus, dk_component scroll);
void dk_focus_scroll_set(dk_focus *focus, dk_component scroll, uint32_t count, uint32_t fit);
/* the package-internal verbs (the draws of the package call them; they are no imports): runtime/apps/ui-components/src/ui_components.h */
uint32_t dk_focus_panel_top(dk_focus *focus, dk_component panel);
uint32_t dk_focus_panel_selected(dk_focus *focus, dk_component panel);
void dk_focus_panel_shown(dk_focus *focus, dk_component panel, uint32_t rows);
uint32_t dk_focus_scroll_top(dk_focus *focus, dk_component scroll);
void dk_focus_scroll_set(dk_focus *focus, dk_component scroll, uint32_t count, uint32_t fit);
uint32_t test_refused(void);
uint32_t test_chord_pushes(void);
uint32_t test_last_chord_count(void);
uint32_t test_last_chord_modal(void);

typedef struct page {
    dk_cell cell[6];
    uint32_t count;
} page;

static uint32_t page_count(void *arg)
{
    return ((page *)arg)->count;
}

static void page_cell(void *arg, uint32_t index, dk_cell *out)
{
    *out = ((page *)arg)->cell[index];
}

static const dk_input_event turn_a = {.kind = DK_INPUT_ENCODER, .control = 0, .delta = 1};
static const dk_input_event right_down = {
    .kind = DK_INPUT_KEY, .control = DK_KEY_RIGHT, .flags = DK_INPUT_FLAG_DOWN};
static const dk_input_event page_down = {
    .kind = DK_INPUT_KEY, .control = DK_KEY_PAGE, .flags = DK_INPUT_FLAG_DOWN};

#define CHECK(n, cond)                                                                             \
    do {                                                                                           \
        if (!(cond))                                                                               \
            return (n);                                                                            \
    } while (0)

int focus_c_run(void)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    page p;
    dk_route out;
    uint32_t before;
    memset(&p, 0, sizeof p);
    memset(&slot, 0, sizeof slot);
    p.count = 6;
    for (uint32_t i = 0; i < 6; i++)
        p.cell[i] = (dk_cell){.min = 0, .max = 15, .value = (int32_t)i, .feel = DK_FEEL_DETENT};
    dk_cells cells = {&p, page_count, page_cell};
    dk_focus_sources src = dk_focus_sources_make(&cells, 0);
    test_set_now(0);

    /* a state nobody initialised is refused, loudly */
    CHECK(1, dk_focus_add_cells(focus, DK_FOCUS_NO_PAGE_KEY, &cells) == DK_FOCUS_NONE);
    CHECK(2, test_refused() == 1);

    /* a struct smaller than the Rust state (a module built with an older, smaller dk_focus) is refused before anything is written */
    memset(&slot, 0xA5, sizeof slot);
    before = test_refused();
    dk_focus_init_sized(focus, 0, 8);
    CHECK(17, test_refused() == before + 1 && slot.block[0] == 0xA5 &&
                  slot.block[sizeof slot - 1] == 0xA5);
    memset(&slot, 0, sizeof slot);
    test_set_now(0);
    dk_focus_init_sized(focus, 0, sizeof slot);
    CHECK(3, focus->size > 0 && focus->version == DK_FOCUS_VERSION);
    /* an empty focus pushes the empty list; the first component added pushes its chords, not modal */
    CHECK(18, test_chord_pushes() == 1 && test_last_chord_count() == 0);
    dk_component page_id = dk_focus_add_cells(focus, DK_FOCUS_NO_PAGE_KEY, &cells);
    CHECK(4, page_id == 0);
    CHECK(19,
          test_chord_pushes() == 2 && test_last_chord_count() > 0 && test_last_chord_modal() == 0);

    /* a turn of encoder A proposes cell 0 one up; the module owns the value */
    dk_focus_route(focus, &turn_a, &src, &out);
    CHECK(5, out.handled == 1 && out.component == page_id && out.kind == DK_COMPONENT_CELLS);
    CHECK(6, out.action == DK_FOCUS_CELLS_CHANGED && out.arg0 == 0 && out.arg1 == 1);

    /* the turned cell shows its value until the block clock has run its settle periods */
    CHECK(7, dk_focus_peeked_cell(focus, page_id, p.count) == 0);
    test_set_now(60 * 1500);
    CHECK(8, dk_focus_peeked_cell(focus, page_id, p.count) == DK_FOCUS_NONE);

    /* RIGHT moves the page, PAGE is the module's */
    CHECK(9, dk_focus_cells_page(focus, page_id, p.count) == 0);
    dk_focus_route(focus, &right_down, &src, &out);
    CHECK(10, out.handled == 1 && out.action == DK_FOCUS_CELLS_PAGE_CHANGED);
    CHECK(11, dk_focus_cells_page(focus, page_id, p.count) == 1);
    dk_focus_route(focus, &page_down, &src, &out);
    CHECK(12, out.handled == 0 && out.action == DK_FOCUS_NO_ACTION && out.arg0 == 0);

    /* a bundle that is missing, or smaller than the first version, is refused before any field is read; the event is not handled */
    before = test_refused();
    dk_focus_route(focus, &turn_a, 0, &out);
    CHECK(20, out.handled == 0 && test_refused() == before + 1);
    dk_focus_sources small = src;
    small.size = 4;
    dk_focus_route(focus, &turn_a, &small, &out);
    CHECK(21, out.handled == 0 && test_refused() == before + 2);
    /* a cells component with no cells in the bundle is refused */
    dk_focus_sources none = dk_focus_sources_make(0, 0);
    dk_focus_route(focus, &turn_a, &none, &out);
    CHECK(22, out.handled == 0 && test_refused() == before + 3);

    /* a stock role steps in module words: a range of 0 to 15 words cannot fit its feel (encoder A turns cell 4 on page 1) */
    p.cell[4] = (dk_cell){.min = 0, .max = 15, .value = 0, .feel = DK_ROW_ENCODER};
    before = test_refused();
    dk_focus_route(focus, &turn_a, &src, &out);
    CHECK(13, out.handled == 0 && test_refused() == before + 1);
    p.cell[4] = (dk_cell){.min = 0, .max = 127 * 256, .value = 0, .feel = DK_ROW_ENCODER};
    dk_focus_init_sized(focus, 0, sizeof slot);
    CHECK(14, dk_focus_add_cells(focus, DK_FOCUS_NO_PAGE_KEY, &cells) == 0);

    /* a choice and a switch */
    p.cell[0] = (dk_cell){.is_choice = 1, .min = 0, .max = 3, .value = 0, .feel = DK_FEEL_CHOICE};
    p.cell[1] = (dk_cell){.min = 0, .max = 1, .value = 0, .feel = DK_FEEL_SWITCH};
    dk_focus_init_sized(focus, 0, sizeof slot);
    CHECK(15, dk_focus_add_cells(focus, DK_FOCUS_NO_PAGE_KEY, &cells) == 0);
    dk_input_event b = {.kind = DK_INPUT_ENCODER, .control = 1, .delta = 1};
    dk_focus_route(focus, &b, &src, &out);
    CHECK(16, out.action == DK_FOCUS_CELLS_CHANGED && out.arg0 == 1 && out.arg1 == 1);
    return 0;
}

/* The layout of dk_chord, for the test that the dkcontrols `Chord` is the same five words (tests/c_seam.rs): a sample with a different value in every field. */
uint32_t focus_chord_size(void)
{
    return (uint32_t)sizeof(dk_chord);
}

void focus_chord_sample(dk_chord *out)
{
    *out = (dk_chord){.kind = DK_INPUT_KEY,
                      .control = DK_KEY_TRIG1 + 2,
                      .group = 1,
                      .set = DK_INPUT_FLAG_DOWN,
                      .clear = DK_INPUT_FLAG_TAP};
}

/* The list through the header: the rows a module builds with its constructors (a group header among them), the cursor and the pick kept by the focus. `focus_c_list_run` returns 0, or the number of the
   first check that failed. */
int focus_c_list_run(void)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    dk_browser_item items[5];
    dk_route out;
    uint32_t before;
    items[0] = dk_browser_item_header("GROUP");
    items[1] = dk_browser_item_make("A", "ONE", 0, 0, 0);
    items[2] = dk_browser_item_make("B", "TWO", 0, 0, 0);
    items[3] = dk_browser_item_header("NEXT GROUP");
    items[4] = dk_browser_item_make("C", "THREE", 0, 0, 0);
    dk_browser_view rows = dk_browser_view_make(items, 5);
    dk_focus_sources src = dk_focus_sources_make(0, &rows);
    const dk_input_event down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_DOWN, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event yes = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_YES, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event yes_tap = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_YES, .flags = DK_INPUT_FLAG_TAP};
    memset(&slot, 0, sizeof slot);
    dk_focus_init_sized(focus, 0, sizeof slot);
    dk_component list = dk_focus_add_list(focus);
    CHECK(1, list == 0);
    /* a view has one list */
    before = test_refused();
    CHECK(2, dk_focus_add_list(focus) == DK_FOCUS_NONE && test_refused() == before + 1);
    /* the cursor starts on a header: it settles on the first row, and DOWN lands on the second */
    CHECK(3, dk_focus_list_selected(focus, list, &rows) == 1);
    dk_focus_route(focus, &down, &src, &out);
    CHECK(4,
          out.handled == 1 && out.kind == DK_COMPONENT_LIST && out.action == DK_FOCUS_LIST_MOVED);
    CHECK(5, dk_focus_list_selected(focus, list, &rows) == 2);
    /* YES on a tap picks the row; the press is taken too */
    dk_focus_route(focus, &yes, &src, &out);
    CHECK(6, out.handled == 1 && out.action == DK_FOCUS_LIST_CONSUMED);
    dk_focus_route(focus, &yes_tap, &src, &out);
    CHECK(7, out.action == DK_FOCUS_LIST_PICKED && out.arg0 == 2);
    /* the module moves the cursor after a sort; a header goes to the row after it */
    dk_focus_list_select(focus, list, &rows, 3);
    CHECK(8, dk_focus_list_selected(focus, list, &rows) == 4);
    /* rows that are not the list's own: a list without rows in the bundle is refused */
    before = test_refused();
    dk_focus_sources none = dk_focus_sources_make(0, 0);
    dk_focus_route(focus, &down, &none, &out);
    CHECK(9, out.handled == 0 && test_refused() == before + 1);
    /* a view smaller than the first version is refused before it is read */
    dk_browser_view small = rows;
    small.size = 4;
    CHECK(10, dk_focus_list_selected(focus, list, &small) == 0 && test_refused() == before + 2);
    return 0;
}

/* the side panel and the scroll view: added beside a list, given the focus by the module, routed through the same call */
int focus_c_panel_run(void)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    dk_browser_item items[3];
    dk_route out;
    uint32_t before;
    items[0] = dk_browser_item_make("A", "ONE", 0, 0, 0);
    items[1] = dk_browser_item_make("B", "TWO", 0, 0, 0);
    items[2] = dk_browser_item_make("C", "THREE", 0, 0, 0);
    dk_browser_view rows = dk_browser_view_make(items, 3);
    dk_focus_sources src = dk_focus_sources_make(0, &rows);
    const dk_input_event right = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_RIGHT, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event right_repeat = {.kind = DK_INPUT_KEY,
                                         .control = DK_KEY_RIGHT,
                                         .flags = DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_REPEAT};
    const dk_input_event down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_DOWN, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event yes_down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_YES, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event yes_tap = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_YES, .flags = DK_INPUT_FLAG_TAP};
    const dk_input_event no_down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_NO, .flags = DK_INPUT_FLAG_DOWN};
    const dk_input_event no_tap = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_NO, .flags = DK_INPUT_FLAG_TAP};
    memset(&slot, 0, sizeof slot);
    dk_focus_init_sized(focus, 0, sizeof slot);
    dk_component list = dk_focus_add_list(focus);
    dk_component panel = dk_focus_add_panel(focus, 1);
    dk_component info = dk_focus_add_scroll(focus);
    CHECK(1, list == 0 && panel == 1 && info == 2);
    CHECK(2, dk_focus_focused(focus) == list);
    /* a bad side is refused, and the focus is as it was */
    before = test_refused();
    CHECK(3, dk_focus_add_panel(focus, 2) == DK_FOCUS_NONE && test_refused() == before + 1);
    /* RIGHT on a row: the list reports it, once, and a repeat is only consumed */
    dk_focus_route(focus, &right, &src, &out);
    CHECK(4, out.handled == 1 && out.action == DK_FOCUS_LIST_ADJUSTED && out.arg0 > 0);
    dk_focus_route(focus, &right_repeat, &src, &out);
    CHECK(5, out.handled == 1 && out.action == DK_FOCUS_LIST_CONSUMED);
    /* the module opens the panel: three rows, the cursor on the first; the focus is the panel's */
    dk_focus_panel_show(focus, panel, 3, 0);
    dk_focus_set(focus, panel);
    CHECK(6, dk_focus_focused(focus) == panel);
    dk_focus_route(focus, &down, &src, &out);
    CHECK(7, out.kind == DK_COMPONENT_PANEL && out.action == DK_FOCUS_PANEL_MOVED &&
                 dk_focus_panel_selected(focus, panel) == 1);
    dk_focus_route(focus, &yes_down, &src, &out);
    dk_focus_route(focus, &yes_tap, &src, &out);
    CHECK(8, out.action == DK_FOCUS_PANEL_PICKED && out.arg0 == 1 && out.component == panel);
    dk_focus_panel_shown(focus, panel, 2);
    CHECK(9, dk_focus_panel_top(focus, panel) == 0);
    dk_focus_route(focus, &no_down, &src, &out);
    dk_focus_route(focus, &no_tap, &src, &out);
    CHECK(10, out.action == DK_FOCUS_PANEL_LEAVE);
    dk_focus_set(focus, list);
    /* the page: 10 rows, a screen of 4; NO on a tap asks to go back */
    dk_focus_scroll_set(focus, info, 10, 4);
    dk_focus_set(focus, info);
    dk_focus_route(focus, &down, &src, &out);
    CHECK(11, out.kind == DK_COMPONENT_SCROLL && out.action == DK_FOCUS_SCROLL_MOVED &&
                  dk_focus_scroll_top(focus, info) == 1);
    dk_focus_scroll_to_top(focus, info);
    CHECK(12, dk_focus_scroll_top(focus, info) == 0);
    dk_focus_route(focus, &no_down, &src, &out);
    dk_focus_route(focus, &no_tap, &src, &out);
    CHECK(13, out.action == DK_FOCUS_SCROLL_BACK);
    /* a component that is not there is refused; a call on a component of another kind too */
    before = test_refused();
    dk_focus_set(focus, 9);
    CHECK(14, test_refused() == before + 1 && dk_focus_focused(focus) == info);
    CHECK(15, dk_focus_panel_selected(focus, list) == 0 && test_refused() == before + 2);
    CHECK(16, dk_focus_scroll_top(focus, panel) == 0 && test_refused() == before + 3);
    return 0;
}
