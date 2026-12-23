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

/* Writes the track's setting. A page callback runs in the UI task as mantra (ui.h: every callback of the desc runs as the module), so the sequencer service's calls that check their caller (the Freeze) accept it. The claim of a track
 * and the publishing of its masks stay in the module's own tick (mantra_sync, in each UI pass): they follow the settings, which change under the module at any time, and the tick is their one place. A stale revision writes nothing: the
 * next frame shows what the store holds.
 * A Freeze (FUNC held, ON turned left) is the one write with two effects, in a fixed order: the track is turned off first, with the frame's revision, and only if that write was made (a stale revision or a failed store writes
 * nothing and mutes nothing: no hidden half-state) are the rested trigs muted. The track is still driven then: it is released by mantra_sync in a later UI pass, and nothing between the write and the mute (the page callback, the
 * Workbench queries, mantra_sync) runs before this function returns. A refused mute leaves the track off with no trig muted, as ON turned left without FUNC does. */
static void write(const frame *f, const page_edit *edit)
{
    track_set_result result = TRACK_SET_STALE;
    int32_t status;
    const uint32_t track = (uint32_t)f->in.track;
    if (edit->generator && edit->has_value)
        status = track_settings_set_param(track, edit->on, edit->generator, edit->param,
                                          edit->value, f->revision, &result);
    else if (edit->generator)
        status = track_settings_set(track, edit->on, edit->generator, 0, 0, f->revision, &result);
    else
        status = track_settings_set_on(track, edit->on, f->revision, &result);
    if (edit->freeze && status == DK_OK && result == TRACK_SET_WRITTEN)
        (void)mantra_freeze(track);
}

static void turn(uint32_t encoder, int32_t delta, uint32_t coarse, uint32_t func)
{
    frame f;
    page_edit edit;
    if (encoder < PAGE_CELLS)
        turned = encoder;
    gather(&f);
    if (page_model_turn(&edit, &f.in, encoder, delta, coarse, func))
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

/* A key. LEFT and RIGHT with a second page of parameters to show are used on the press; their release is theirs too (the view gets only the releases of the presses it took). Every other key is not
 * used, so the pool's defaults apply: NO leaves the page, and PAGE, PLAY, STOP, REC and TRK + trig go on to the firmware (PAGE and the arrows of a track with one page move the pattern page the trig keys show,
 * when the firmware gets them: see the README). YES and the trig keys are stopped by the pool. */
static int32_t key(uint32_t code, uint32_t flags)
{
    if (code == DK_KEY_LEFT || code == DK_KEY_RIGHT)
        return (flags & DK_INPUT_FLAG_DOWN) ? step_page(code == DK_KEY_LEFT ? -1 : 1) : 1;
    return 0;
}

static int32_t input(void *arg, const dk_input_event *event)
{
    (void)arg;
    if (event->kind == DK_INPUT_KEY)
        return key(event->control, event->flags);
    if (event->kind == DK_INPUT_ENCODER)
        turn(event->control, event->delta, event->coarse, (event->flags & DK_INPUT_FLAG_FUNC) != 0);
    return 1;
}

void mantra_page_init(dk_ui *ui_handle)
{
    ui = ui_handle;
}

void mantra_page_open(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    if (!ui)
        return;
    const dk_ui_view_desc desc = {
        .size = sizeof desc, .id = "mantra", .draw = draw, .input = input};
    page = 0;
    turned = PAGE_VIEW_NO_CELL;
    (void)dk_ui_view_toggle(ui, &desc);
}
