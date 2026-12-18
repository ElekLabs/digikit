/* mantra_page: see mantra_page.h. The page keeps the view and two numbers: the page of parameters and the cell that was turned last (it shows its value). Everything else is read in each frame and in each
 * input: the selected track, its setting, its owner, its length, the page of steps the trig keys show, the step playing and the steps in force. Input is the part that will change with the key and turn rules
 * (the flags word, the control as a role, the size and id of the view): it is all in `input` below. */
#include "mantra_page.h"

#include <dk_glyphs.h>

#include "generators.h"
#include "mantra.h"
#include "page_model.h"
#include "page_view.h"
#include "track_settings.h"

static dk_ui *ui;
static dk_ui_view *view;
static uint32_t page;
static uint32_t turned = PAGE_VIEW_NO_CELL;

/* What one frame or one input is made from: the selected track and what the module knows of it. */
typedef struct frame {
    page_input in;
    track_setting setting;
    uint32_t revision;
} frame;

/* The revision is read before the setting, so a change in between makes the write that follows stale and it writes nothing. */
static void gather(frame *f)
{
    const int32_t track = dk_selected_track();
    f->in = (page_input){.generators = dk_generators,
                         .generator_count = dk_generators_count,
                         .track = -1,
                         .page = page};
    if (track < 0 || (uint32_t)track >= mantra_track_count())
        return;
    f->revision = track_settings_track_revision((uint32_t)track);
    track_settings_read((uint32_t)track, &f->setting);
    f->in.track = track;
    f->in.setting = &f->setting;
    f->in.taken = (mantra_blocked() >> track) & 1u;
    f->in.length = mantra_track_length((uint32_t)track);
    f->in.steps_page = mantra_pattern_page();
    f->in.position = mantra_position((uint32_t)track);
}

/* The steps that play: what mantra says plays now on a driven track, every step when it does not drive the track. */
static void steps_in_force(const frame *f, uint8_t mask[GENERATOR_MASK_BYTES])
{
    uint32_t pass;
    generators_all_steps(mask);
    if (f->in.track >= 0 && ((mantra_driven() >> f->in.track) & 1u))
        (void)mantra_now((uint32_t)f->in.track, &pass, mask);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    frame f;
    page_model model;
    uint8_t mask[GENERATOR_MASK_BYTES];
    gather(&f);
    page_model_make(&model, &f.in);
    steps_in_force(&f, mask);
    page_view_draw(canvas, &model, mask, turned, &dk_glyph_widget_knob, &dk_glyph_widget_switch);
}

/* Writes the track's setting. The module's own tick (mantra_sync, in each UI pass) claims the track and publishes its masks: a view callback runs as the UI module, which the sequencer service refuses a claim from. A stale revision writes nothing: the next frame shows what the store holds. */
static void write(const frame *f, const page_edit *edit)
{
    track_set_result result;
    const uint32_t track = (uint32_t)f->in.track;
    if (edit->generator && edit->has_value)
        (void)track_settings_set_param(track, edit->on, edit->generator, edit->param, edit->value,
                                       f->revision, &result);
    else if (edit->generator)
        (void)track_settings_set(track, edit->on, edit->generator, 0, 0, f->revision, &result);
    else
        (void)track_settings_set_on(track, edit->on, f->revision, &result);
}

static void turn(uint32_t encoder, int32_t delta, uint32_t coarse)
{
    frame f;
    page_edit edit;
    if (encoder < PAGE_CELLS)
        turned = encoder;
    gather(&f);
    if (page_model_turn(&edit, &f.in, encoder, delta, coarse))
        write(&f, &edit);
}

/* LEFT and RIGHT move between the pages of parameters when there is more than one; otherwise the key is not used. */
static int32_t step_page(int32_t direction)
{
    frame f;
    page_model model;
    gather(&f);
    page_model_make(&model, &f.in);
    if (model.pages < 2u)
        return 0;
    page = page_model_step(&model, direction);
    turned = PAGE_VIEW_NO_CELL;
    return 1;
}

/* A key. NO, and LEFT and RIGHT with a second page of parameters to show, are used on the press; their release is theirs too (the view gets only the releases of the presses it took). Every other key is
 * not used, so it goes on to the stock views: PAGE and the arrows of a track with one page move the pattern page the trig keys show (when the firmware gets them: see the README), and PLAY, STOP, REC and TRK + trig
 * work with the page open. A plain trig goes on too, which the coming rule will stop at the page. */
static int32_t key(uint32_t code, uint32_t pressed)
{
    if (code == DK_KEY_NO) {
        if (pressed)
            dk_ui_view_close(view);
        return 1;
    }
    if (code == DK_KEY_LEFT || code == DK_KEY_RIGHT)
        return pressed ? step_page(code == DK_KEY_LEFT ? -1 : 1) : 1;
    return 0;
}

static int32_t input(void *arg, const dk_input_event *event)
{
    (void)arg;
    if (event->kind == DK_INPUT_KEY)
        return key(event->control, event->pressed);
    if (event->kind == DK_INPUT_ENCODER)
        turn(event->control, event->delta, event->coarse);
    return 1;
}

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

void mantra_page_init(dk_ui *ui_handle)
{
    ui = ui_handle;
    view = 0;
}

void mantra_page_open(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    if (!ui)
        return;
    if (view) {
        dk_ui_view_close(view);
        return;
    }
    const dk_ui_view_desc desc = {.draw = draw, .closed = closed};
    page = 0;
    turned = PAGE_VIEW_NO_CELL;
    view = dk_ui_view_open(ui, &desc);
    if (view)
        dk_ui_view_set_input(view, input);
}
