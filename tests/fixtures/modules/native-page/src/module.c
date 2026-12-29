/* Neutral SDK fixture: the second native page reuses two saved words.
 * LOCAL zoom is UI-only state, independent per source track. The turn callback reads START by name (dk_param_find, dk_param_get), which asks the machines service from
 * a native page's turn, outside the service's owner: the status itself is the observed value. */
#include <stddef.h>
#include <dk/machines/gen/imports.h>
#include <dk/machines/gen/machine.h>
#include <dk/page/page.h>
#include <dk/design/glyph.h>
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk/platform/host.h>
#include "frame-layout.h"

/* The state and the canvas the machines service builds have this layout: the numbers of frame-layout.h are the structs as the ColdFire compiler lays them out (the host build
 * of this file, in the state test, has 8-byte pointers). */
#ifdef __m68k__
_Static_assert(sizeof(dk_page_state) == NP_STATE_BYTES, "dk_page_state size");
_Static_assert(offsetof(dk_page_state, version) == NP_OFF_VERSION, "version");
_Static_assert(offsetof(dk_page_state, size) == NP_OFF_SIZE, "size");
_Static_assert(offsetof(dk_page_state, track) == NP_OFF_TRACK, "track");
_Static_assert(offsetof(dk_page_state, params) == NP_OFF_PARAMS, "params");
_Static_assert(offsetof(dk_page_state, word_count) == NP_OFF_WORD_COUNT, "word_count");
_Static_assert(offsetof(dk_page_state, word_values) == NP_OFF_WORD_VALUES, "word_values");
_Static_assert(offsetof(dk_page_state, level) == NP_OFF_LEVEL, "level");
_Static_assert(offsetof(dk_page_state, word_steps) == NP_OFF_WORD_STEPS, "word_steps");
_Static_assert(sizeof(dk_canvas) == NP_CANVAS_BYTES, "dk_canvas size");
_Static_assert(offsetof(dk_canvas, width) == NP_OFF_CANVAS_WIDTH, "canvas.width");
_Static_assert(offsetof(dk_canvas, height) == NP_OFF_CANVAS_HEIGHT, "canvas.height");
_Static_assert(offsetof(dk_canvas, text) == NP_OFF_CANVAS_CALLS, "canvas.text");
_Static_assert(offsetof(dk_canvas, glyph) == NP_OFF_CANVAS_CALLS + 4 * 8, "canvas.glyph");
_Static_assert(offsetof(dk_canvas, text_height_in) == NP_OFF_CANVAS_CALLS + 4 * 9,
               "canvas.text_height_in");
#endif

/* The page's own glyph: a 9 x 9 box, empty (frame 0) and filled (frame 1); bit 31 of a column is its top row. */
static const uint32_t box_frames[18] = {
    0xff800000u, 0x80800000u, 0x80800000u, 0x80800000u, 0x80800000u, 0x80800000u,
    0x80800000u, 0x80800000u, 0xff800000u, 0xff800000u, 0xff800000u, 0xff800000u,
    0xff800000u, 0xff800000u, 0xff800000u, 0xff800000u, 0xff800000u, 0xff800000u,
};
static const dk_glyph box = {.w = 9,
                             .h = 9,
                             .kind = DK_GLYPH_KIND_STATES,
                             .frame_count = 2,
                             .state_count = 2,
                             .frames = box_frames};

static void native_draw(void *arg, const dk_canvas *canvas, const dk_page_state *frame);
static void native_input(void *arg, const dk_input_event *event, const dk_page_state *state);

static int32_t zoom[16];
/* Exported measurements let the harness check state without inferring numbers from pixels. */
uint32_t native_draws, native_events, native_track;
int32_t native_start_seen, native_end_seen, native_zoom_seen, native_level_seen;
/* What reading START by name answered in the last turn callback (0x7fffffff before any): DK_OK or an error. */
int32_t native_param_seen = 0x7fffffff;

/* Read-only test observation; no parameter or UI mutations through RPC. */
static int32_t status(uint32_t cmd, uint32_t seq, const void *request, uint32_t len, void *reply)
{
    uint8_t *out = reply;
    (void)cmd;
    (void)seq;
    (void)request;
    if (len)
        return -1;
    uint32_t words[] = {native_draws,
                        native_events,
                        native_track,
                        (uint32_t)native_start_seen,
                        (uint32_t)native_end_seen,
                        (uint32_t)native_zoom_seen,
                        (uint32_t)native_level_seen,
                        (uint32_t)native_param_seen};
    for (unsigned i = 0; i < 8; i++) {
        out[4 * i] = words[i] >> 24;
        out[4 * i + 1] = words[i] >> 16;
        out[4 * i + 2] = words[i] >> 8;
        out[4 * i + 3] = words[i];
    }
    return sizeof(words);
}

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "native", .label = "NATIVE", .short_label = "NAT"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "start",
     .unit = "native",
     .label = "Start",
     .short_label = "START",
     .max = 127 << 8,
     .def = 16 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "end",
     .unit = "native",
     .label = "End",
     .short_label = "END",
     .max = 127 << 8,
     .def = 112 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the texts of the knob page, and the canvas page: it shows the two words, with a control of its own between them */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "native", .label = "Native proof", .short_label = "NAT"},
    {.size = sizeof(dk_page_def),
     .unit = "native",
     .label = "Native proof",
     .short_label = "NAT",
     .draw = native_draw,
     .input = native_input,
     .binds = {[0] = {DK_BIND_PARAM, 0, {0}},
               [2] = {DK_BIND_LOCAL, 0, {0}},
               [7] = {DK_BIND_PARAM, 1, {0}}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return dk_host_register(0x3e, 1, status);
}

const dk_module_def dk_module = {.init = init};

static void number(const dk_canvas *canvas, int x, int y, int value)
{
    char text[12];
    char *at = text + sizeof(text) - 1;
    *at = 0;
    unsigned mag = value < 0 ? (unsigned)-value : (unsigned)value;
    do {
        *--at = (char)('0' + mag % 10);
        mag /= 10;
    } while (mag);
    if (value < 0)
        *--at = '-';
    canvas->text(canvas, x, y, at);
}

static void native_draw(void *arg, const dk_canvas *canvas, const dk_page_state *frame)
{
    (void)arg;
    if (frame->version != 1 || frame->size < sizeof(*frame) || frame->track >= 16)
        return;
    native_draws++;
    /* the call of a page into the machines service: the usual step of START's knob, so its turns are those of a page that sets nothing */
    (void)dk_machine_page_set_turn_scale(0, 256);
    native_track = frame->track;
    native_start_seen = frame->params[0];
    native_end_seen = frame->params[7];
    native_zoom_seen = zoom[frame->track];
    native_level_seen = frame->level;
    canvas->glyph(canvas, &box, frame->level != 0, 80, 0);
    canvas->text(canvas, 0, 2, "LEVEL");
    number(canvas, 32, 2, frame->level);
    canvas->text(canvas, 0, 13, "START");
    canvas->text(canvas, 38, 13, "ZOOM");
    canvas->text(canvas, 76, 13, "END");
    number(canvas, 0, 22, frame->params[0] >> 8);
    number(canvas, 42, 22, zoom[frame->track]);
    number(canvas, 76, 22, frame->params[7] >> 8);
    /* Deliberately cross the canvas edges: the adapter clips both shapes. */
    canvas->fill_rect(canvas, -12, 34, 30, 39, -1);
    canvas->fill_rect(canvas, 66, 44, (int)canvas->width + 12, (int)canvas->height + 8, -1);
}

static void native_input(void *arg, const dk_input_event *event, const dk_page_state *state)
{
    (void)arg;
    if (event->kind != DK_INPUT_ENCODER || state->track >= 16 || event->control != 0)
        return;
    dk_param_id start;
    int32_t value;
    int32_t rc = dk_param_find("test/native-page", "start", &start);
    native_param_seen = rc == DK_OK ? dk_param_get(start, state->track, &value) : rc;
    int next = zoom[state->track] + event->delta;
    zoom[state->track] = next < 0 ? 0 : next > 127 ? 127 : next;
    native_events++;
}
