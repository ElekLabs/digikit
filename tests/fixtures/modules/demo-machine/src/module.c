/* test/demo-machine: a machine of the design system, declared from the parameter table of src/demo.h (one table, read here to register and in src/page.c to draw).
   The knob page `DEMO` holds the words (six: the most a device gives a machine); two canvas pages show the parameters in the stock 4 x 2 grid (six cells, then three, and placeholders),
   each bound to the encoders of its first cells. The parameters after the words (the switch, the choice, the zoom) are local controls. The voices do nothing (src/voice/peer.c, src/dsp/machine.s). */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/core/bytes.h>
#include <dk/page/page.h>
#include <dk/platform/host.h>
#include <dk_glyphs.h>
#include <dk/platform/canvas_record.h>
#include "demo.h"

enum { TRACKS = 16 };

/* The glyphs the table names: a module links the glyphs its sources spell, so this list holds the glyphs of the ids of src/page.c; `init` checks that it covers every id of the table. */
const dk_glyph *demo_glyph(const char *id)
{
    static const struct {
        const char *id;
        const dk_glyph *glyph;
    } glyphs[] = {
        {"env/decay", &dk_glyph_env_decay},
        {"filter/cutoff", &dk_glyph_filter_cutoff},
        {"play/slot", &dk_glyph_play_slot},
        {"play/zoom", &dk_glyph_play_zoom},
        {"wave/saw", &dk_glyph_wave_saw},
        {"wave/sine", &dk_glyph_wave_sine},
        {"wave/square", &dk_glyph_wave_square},
        {"wave/tri", &dk_glyph_wave_tri},
        {"widget/fader", &dk_glyph_widget_fader},
        {"widget/knob-bipolar", &dk_glyph_widget_knob_bipolar},
        {"widget/switch", &dk_glyph_widget_switch},
        {"widget/tune", &dk_glyph_widget_tune},
    };
    for (uint32_t i = 0; id && i < sizeof glyphs / sizeof glyphs[0]; i++) {
        const char *a = glyphs[i].id;
        const char *b = id;
        while (*a && *a == *b) {
            a++;
            b++;
        }
        if (*a == *b)
            return glyphs[i].glyph;
    }
    return 0;
}

/* The view of each track: the values the pages show and the selected cell. It is taken from the words at each draw (the firmware edits them); only the zoom is the module's. */
static demo_view views[TRACKS];
static uint8_t seen[TRACKS];

static demo_view *view_of(const dk_page_state *state)
{
    demo_view *view;
    if (state->version != 1 || state->size < sizeof(*state) || state->track >= TRACKS ||
        state->word_count < demo_word_count())
        return 0;
    view = &views[state->track];
    if (!seen[state->track]) {
        demo_view_defaults(view);
        demo_view_observe(view, state);
        view->selected = -1;
        seen[state->track] = 1;
    }
    return view;
}

/* What the last draw showed, for the device test (command REPORT): the page, the view and the boxes of the text it drew (the pixels inside them are the firmware font's, which the
   host goldens do not have). `boxes` is 0xffffffff while a draw is under way. */
enum {
    REPORT = 0x0f,
    MAX_BOXES = 24,
    REPORT_FIXED = 20,
    REPORT_HEAD = REPORT_FIXED + DEMO_PARAMS * 4
};
static struct {
    volatile uint32_t draws, boxes, page;
    int32_t selected;
    int32_t value[DEMO_PARAMS];
    int32_t box[MAX_BOXES][4];
} shown = {0, 0xffffffffu, 0, -1, {0}, {{0}}};

static void note(void *arg, int32_t x, int32_t y, int32_t w, int32_t h)
{
    uint32_t n = shown.boxes;
    (void)arg;
    if (n >= MAX_BOXES)
        return;
    shown.box[n][0] = x;
    shown.box[n][1] = y;
    shown.box[n][2] = w;
    shown.box[n][3] = h;
    shown.boxes = n + 1;
}

static void page_draw(void *arg, const dk_canvas *canvas, const dk_page_state *state)
{
    demo_view *view = view_of(state);
    if (view) {
        dk_recorder rec = dk_recorder_make(canvas, note, 0);
        demo_view_observe(view, state);
        shown.boxes = 0;
        demo_page_draw(&rec.canvas, (uint32_t)(uintptr_t)arg, view);
        shown.page = (uint32_t)(uintptr_t)arg;
        shown.selected = view->selected;
        for (uint32_t i = 0; i < DEMO_PARAMS; i++)
            shown.value[i] = view->value[i];
        shown.draws++;
    }
}

/* REPORT, no body; reply, big-endian words: 0 page of the last draw, 4 draws, 8 the box count, 12 the selected parameter (-1 none), 16 the parameter count N, 20 the value of
   each of the N parameters (units), then the text boxes of the draw, 16 bytes each (x, y, w, h in the page canvas). The box count is 0xffffffff while a draw is under way. The report
   says its own counts: a reader takes N and the box count from it. */
static int32_t command(uint32_t cmd, uint32_t seq, const void *request, uint32_t len, void *reply)
{
    uint8_t *out = reply;
    uint32_t n = shown.boxes;
    (void)seq;
    (void)request;
    if (cmd != REPORT || len != 0)
        return -50;
    dk_bytes_put32(out + 0, shown.page);
    dk_bytes_put32(out + 4, shown.draws);
    dk_bytes_put32(out + 8, n);
    dk_bytes_put32(out + 12, (uint32_t)shown.selected);
    dk_bytes_put32(out + 16, DEMO_PARAMS);
    for (uint32_t i = 0; i < DEMO_PARAMS; i++)
        dk_bytes_put32(out + REPORT_FIXED + i * 4, (uint32_t)shown.value[i]);
    if (n == 0xffffffffu)
        n = 0;
    for (uint32_t i = 0; i < n; i++)
        for (uint32_t k = 0; k < 4; k++)
            dk_bytes_put32(out + REPORT_HEAD + i * 16 + k * 4, (uint32_t)shown.box[i][k]);
    return (int32_t)(REPORT_HEAD + n * 16);
}

/* a local control (the parameters after the words, in table order): one step for each count, within its range */
static void page_input(void *arg, const dk_input_event *event, const dk_page_state *state)
{
    demo_view *view = view_of(state);
    uint32_t index = demo_word_count() + event->control;
    (void)arg;
    if (!view || event->kind != DK_INPUT_ENCODER || index >= DEMO_PARAMS)
        return;
    view->value[index] = dk_table_clamp(view->value[index] + event->delta, &demo_params[index]);
    view->selected = (int32_t)index;
}

/* The words of `demo_params` (src/page.c) as the device takes them, in order, and the two canvas pages: cell i of a page is encoder i; the parameters after the words are local controls. */
const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "demo", .label = "DEMO", .short_label = "DEM"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "cutoff",
     .unit = "demo",
     .label = "Cutoff",
     .short_label = "CUT",
     .glyph = &dk_glyph_filter_cutoff,
     .max = 127 << 8,
     .def = 100 << 8,
     .feel = DK_ROW_ENCODER},
    {.size = sizeof(dk_parameter_def),
     .id = "decay",
     .unit = "demo",
     .label = "Decay",
     .short_label = "DEC",
     .glyph = &dk_glyph_env_decay,
     .max = 127 << 8,
     .def = 40 << 8,
     .feel = DK_ROW_ENCODER},
    {.size = sizeof(dk_parameter_def),
     .id = "pan",
     .unit = "demo",
     .label = "Pan",
     .short_label = "PAN",
     .glyph = &dk_glyph_widget_knob_bipolar,
     .max = 127 << 8,
     .def = 64 << 8,
     .feel = DK_ROW_PAN},
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "demo",
     .label = "Level",
     .short_label = "LEV",
     .glyph = &dk_glyph_widget_fader,
     .max = 127 << 8,
     .def = 100 << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "tune",
     .unit = "demo",
     .label = "Tune",
     .short_label = "TUNE",
     .glyph = &dk_glyph_widget_tune,
     .min = 4 << 8,
     .max = 124 << 8,
     .def = 64 << 8,
     .feel = DK_ROW_TUNE},
    {.size = sizeof(dk_parameter_def),
     .id = "sample",
     .unit = "demo",
     .label = "Sample",
     .short_label = "SMP",
     .glyph = &dk_glyph_play_slot,
     .max = 15 << 8,
     .def = 3 << 8,
     .feel = DK_ROW_SLOT},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def),
     .unit = "demo",
     .label = "VOICE",
     .short_label = "DEM",
     .draw = page_draw,
     .input = page_input,
     .binds = {{DK_BIND_PARAM, 0},
               {DK_BIND_PARAM, 1},
               {DK_BIND_PARAM, 2},
               {DK_BIND_PARAM, 3},
               {DK_BIND_PARAM, 4},
               {DK_BIND_PARAM, 5}}},
    {.size = sizeof(dk_page_def),
     .unit = "demo",
     .label = "LOCAL",
     .short_label = "DEM",
     .draw = page_draw,
     .input = page_input,
     .arg = (void *)1,
     .binds = {{DK_BIND_LOCAL, 0}, {DK_BIND_LOCAL, 1}, {DK_BIND_LOCAL, 2}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    if (dk_table_glyphs_known(demo_glyph, demo_params, DEMO_PARAMS) != 0)
        return DK_E_FORMAT;
    return dk_host_register(REPORT, 1, command);
}

const dk_module_def dk_module = {.init = init};
