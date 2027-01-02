/* The device page over the module and fake view pool, canvas, settings and sequencer, on the real
 * `dk_focus`. A resting knob ignores its first counts, as the stock knobs do. */
#ifndef FAKE_PAGE_H
#define FAKE_PAGE_H
#include <dk_focus_host.h>

#include <dk/shared/keys.h>

#include "fake-canvas.h"
#include "fake-input.h"
#include "fake-module.h"
#include "fake-scripts.h"

#include "page/mantra_page.h"

/* ---- the made-up scripts: "duo" plays every fourth step, "quad" every other step from the pass's parity ---- */
static const script_vm_description duo = {
    .param_count = 2,
    .description = "Two parameters",
    .params = {{"density", "", 0, 0, SCRIPT_VM_LENGTH_BOUND, 4},
               {"shape", "Plain\0Wide", 2, 0, 1, 0}},
};
static const script_vm_description quad = {
    .param_count = 4,
    .description = "Four parameters",
    .params = {{"aa", "", 0, 0, 9, 1},
               {"bb", "", 0, 0, 9, 2},
               {"cc", "X\0Y\0Z", 3, 0, 2, 0},
               {"dd", "", 0, 0, 9, 5}},
};
const script_vm_description *const fake_declarations[] = {&duo, &quad};
const uint32_t fake_declaration_count = 2;
static const uint8_t fake_files[2] = {0, 1};
const shipped_script shipped_scripts[] = {{"duo", &fake_files[0], 1}, {"quad", &fake_files[1], 1}};
const uint32_t shipped_scripts_count = 2;

static void page_steps(const uint8_t *script, const script_vm_inputs *in, uint8_t mask[16])
{
    for (uint32_t s = 0; s < in->length; ++s)
        if (script[0] ? s % 2u == in->pass % 2u : s % 4u == 0)
            mask[s >> 3] = (uint8_t)(mask[s >> 3] | (1u << (s & 7)));
}

static const uint32_t knob_frame[17] = {1};
const dk_glyph dk_glyph_widget_knob = {.w = 17, .h = 17, .frame_count = 1, .frames = knob_frame};
const dk_glyph dk_glyph_widget_switch = {.w = 17, .h = 17, .frame_count = 1, .frames = knob_frame};

/* ---- the fake view pool: the callbacks of the open view, which the driver calls as the pool does ---- */
static int selected_track;
static dk_ui_view_desc view_desc;
static fake_input_fn *view_input;
static int view_is_open;
static uint32_t view_opens, view_toggles;
static int view_token;

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    (void)ui;
    assert(desc->size == sizeof *desc && desc->id && desc->draw);
    view_desc = *desc;
    view_input = desc->input;
    view_is_open = 1;
    ++view_opens;
    return (dk_ui_view *)&view_token;
}
/* The pool closes and toggles views (tested in runtime/platform/ui/host/tests/views.rs).
 * The fake only counts the toggles and opens. */
dk_ui_view *dk_ui_view_toggle(dk_ui *ui, const dk_ui_view_desc *desc)
{
    ++view_toggles;
    return dk_ui_view_open(ui, desc);
}
int32_t dk_selected_track(void)
{
    return selected_track;
}

/* The rows of the canvas from here on are the step row. */
enum { STEPS_TOP = 40 };

static fake_canvas canvas;
static dk_ui *const ui_token = (dk_ui *)&view_token;

static inline void begin(void)
{
    dk_focus_host_set_now(0);
    fake_settings_after_get = 0;
    fake_steps = page_steps;
    reset();
    selected_track = 0;
    view_is_open = 0;
    view_opens = view_toggles = 0;
    load();
    mantra_page_init(ui_token);
    mantra_page_open(0, 0);
    assert(view_is_open && view_desc.draw && view_input && "the page opens with its input");
}

static inline void frame(void)
{
    fake_canvas_clear(&canvas);
    view_desc.draw(view_desc.arg, &canvas.base);
}

static inline int32_t key(uint32_t code, uint32_t pressed)
{
    return fake_input_key(view_input, view_desc.arg, code, pressed);
}

static inline void turn(uint32_t encoder, int32_t delta, uint32_t coarse)
{
    assert(fake_input_turn(view_input, view_desc.arg, encoder, delta, coarse) == 1 &&
           "a turn is always used");
    sync_now();
}

static inline void turn_func(uint32_t encoder, int32_t delta, uint32_t coarse)
{
    assert(fake_input_turn_func(view_input, view_desc.arg, encoder, delta, coarse) == 1 &&
           "a turn is always used");
    sync_now();
}

/* A resting knob ignores one event of 8 counts. The next event steps. */
static inline void wake(uint32_t encoder, int32_t direction)
{
    turn(encoder, 8 * direction, 0);
}

/* Turns single counts until the store is written. */
static inline void nudge(uint32_t encoder, int32_t direction)
{
    const uint32_t puts = fake_settings.puts;
    for (uint32_t n = 0; n < 40u && fake_settings.puts == puts; ++n)
        turn(encoder, direction, 0);
    assert(fake_settings.puts != puts && "the knob stepped");
}

/* 22 counts make at most one step: up to 16 are ignored, then 6 make a step. */
static inline void click_func(uint32_t encoder, int32_t direction, uint32_t func)
{
    for (uint32_t n = 0; n < 22u; ++n) {
        if (func)
            turn_func(encoder, direction, 0);
        else
            turn(encoder, direction, 0);
    }
}
static inline void click(uint32_t encoder, int32_t direction)
{
    click_func(encoder, direction, 0);
}

/* Two events, as the knob can ignore the first. */
static inline void spin(uint32_t encoder, int32_t direction)
{
    turn(encoder, 200 * direction, 1);
    turn(encoder, 200 * direction, 1);
}

static inline track_setting stored(uint32_t track)
{
    track_setting s;
    track_settings_read(track, &s);
    return s;
}

static inline void set_on(uint32_t track, uint32_t on, const char *generator)
{
    track_set_result r;
    assert(track_settings_set(track, on, script_store_find_name(generator), 0, 0,
                              track_settings_track_revision(track), &r) == DK_OK);
}

#endif
