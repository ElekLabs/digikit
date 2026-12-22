/* The C side of dk_focus over the host glue: the header's own types and prototypes, called as a module calls them. `focus_c_run` returns 0, or the number of the first check that failed.
   The host (tests/c_seam.rs) provides the clock and counts the refusals. On a 64-bit host the Rust `Focus` is larger than DK_FOCUS_WORDS words, so the state sits in a bigger block. */
#include <dk/ui/controls/focus.h>
#include <stdint.h>
#include <string.h>

void test_set_now(uint32_t blocks);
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
    dk_focus_sources src = dk_focus_sources_make(&cells);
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
    dk_focus_sources none = dk_focus_sources_make(0);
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
