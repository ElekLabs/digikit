/* mantra_page: see mantra_page.h. The page keeps the view and its focus: a page of cells whose behaviour is the system package's (`dk_focus`: the turns, their feel, the pages and the value shown after a
 * turn). Everything else is read in each frame and in each input: the selected track, its setting, its owner, its length, the page of steps the trig keys show, the step playing and the steps in force.
 * Input is the part that will change with the key and turn rules (the flags word, the control as a role, the size and id of the view): it is all in `input` below. */
#include "mantra_page.h"

#include <dk/ui/controls/focus.h>
#include <dk/ui/ui.h>
#include <dk_glyphs.h>

#include "generators.h"
#include "mantra.h"
#include "mantra_cells.h"
#include "mantra_steps.h"
#include "page_title.h"
#include "track_settings.h"

/* The pixels of the stock parameter page (finding 203 section 7): the title strip on top; four knob cells where the stock page's first row has them (the highlight of cell c starts at x 21 + 26c, its top
 * row is y 13), the space left of them empty; the page dots at the right edge. */
enum {
    CELLS_PER_PAGE = 4,
    KNOBS_X = 21,
    KNOBS_Y = 13,
    KNOBS_W = (CELLS_PER_PAGE - 1) * DK_PARAM_CELL_PITCH + DK_PARAM_CELL_W,
    DOTS_X = 125,
    STATE_UNIT = 256
};

static dk_ui *ui;
static dk_focus focus;
static dk_component cells_component = DK_FOCUS_NONE;

/* What one frame or one input is made from: the selected track and what the module knows of it. */
typedef struct frame {
    track_input in;
    track_setting setting;
    uint32_t revision;
} frame;

/* The revision is read before the setting, so a change in between makes the write that follows stale and it writes nothing. */
static void gather(frame *f)
{
    const int32_t track = dk_selected_track();
    f->in = (track_input){
        .generators = dk_generators, .generator_count = dk_generators_count, .track = -1};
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

static uint32_t cell_count(void *arg)
{
    return track_cells_count(&((const frame *)arg)->in);
}

static void cell_of(void *arg, uint32_t index, dk_cell *out)
{
    track_cells_fill(&((const frame *)arg)->in, index, out);
}

static dk_cells cells_of(frame *f)
{
    return (dk_cells){f, cell_count, cell_of};
}

/* The value in capitals, as the stock cells show theirs: a lower-case value has descenders that run below the 25 rows of the highlight. `dk_param_text` then cuts it to the whole characters that fit the cell. */
static const char *capitals(char out[DK_PARAM_TEXT_MAX + 1], const char *from)
{
    uint32_t n = 0;
    for (; from[n] && n < DK_PARAM_TEXT_MAX; ++n)
        out[n] = from[n] >= 'a' && from[n] <= 'z' ? (char)(from[n] - 'a' + 'A') : from[n];
    out[n] = 0;
    return out;
}

static void show_cell(dk_param_cell *to, const track_cell_face *face, uint32_t selected,
                      char text[DK_PARAM_TEXT_MAX + 1])
{
    *to = dk_param_cell_make(face->label, NULL, face->value, face->min, face->max);
    to->value_text = capitals(text, face->text);
    to->selected = selected;
    if (!face->toggle)
        return;
    /* a states glyph (the switch) takes its state in knob units, 256 to the state */
    to->glyph = &dk_glyph_widget_switch;
    to->value = face->value * STATE_UNIT;
    to->max = face->max * STATE_UNIT;
}

/* The four cells of the page shown; the one turned last shows its value, inverted, as the stock knob cells do. */
static void draw_knobs(const dk_canvas *canvas, const track_input *in)
{
    const uint32_t count = track_cells_count(in);
    const uint32_t first = dk_focus_cells_page(&focus, cells_component, count) * CELLS_PER_PAGE;
    const int32_t peeked = dk_focus_peeked_cell(&focus, cells_component, count);
    const dk_sub_canvas box = dk_canvas_sub(canvas, KNOBS_X, KNOBS_Y, KNOBS_W, DK_PARAM_ROW_H);
    dk_param_cell row[CELLS_PER_PAGE];
    track_cell_face face[CELLS_PER_PAGE];
    char text[CELLS_PER_PAGE][DK_PARAM_TEXT_MAX + 1];
    for (uint32_t k = 0; k < CELLS_PER_PAGE; ++k) {
        if (first + k < count) {
            track_cells_face(in, first + k, &face[k]);
            show_cell(&row[k], &face[k], peeked == (int32_t)(first + k), text[k]);
        } else {
            row[k] = dk_param_cell_make(NULL, NULL, 0, 0, 0);
            row[k].state = DK_CELL_EMPTY;
        }
    }
    dk_param_row_draw(&box.canvas, row, CELLS_PER_PAGE, &dk_glyph_widget_knob, NULL);
}

static void draw_dots(const dk_canvas *canvas, const track_input *in)
{
    const uint32_t count = track_cells_count(in);
    const dk_sub_canvas box =
        dk_canvas_sub(canvas, DOTS_X, 0, DK_PAGE_DOTS_WIDTH, (int32_t)canvas->height);
    dk_page_dots_draw(&box.canvas, dk_focus_cells_page(&focus, cells_component, count),
                      dk_focus_cells_pages(count), NULL);
}

/* The steps that play: what mantra says plays now on a driven track, every step when it does not drive the track. */
static void steps_in_force(const track_input *in, uint8_t mask[GENERATOR_MASK_BYTES])
{
    uint32_t pass;
    generators_all_steps(mask);
    if (in->track >= 0 && ((mantra_driven() >> in->track) & 1u))
        (void)mantra_now((uint32_t)in->track, &pass, mask);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    frame f;
    char title[PAGE_TITLE_MAX];
    gather(&f);
    page_title_make(title, &f.in);
    const dk_sub_canvas strip =
        dk_canvas_sub(canvas, 0, 0, (int32_t)canvas->width, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&strip.canvas, title, NULL);
    draw_knobs(canvas, &f.in);
    draw_dots(canvas, &f.in);
    if (f.in.track < 0)
        return;
    uint8_t mask[GENERATOR_MASK_BYTES];
    steps_in_force(&f.in, mask);
    const mantra_steps steps = mantra_steps_make(&f.in);
    mantra_steps_draw(canvas, &steps, mask);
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

/* The focus takes the turns of the encoders and LEFT and RIGHT between two pages of cells; what it changed is written. Every other key is not used, so the pool's defaults apply: NO leaves the page, and
 * PAGE, PLAY, STOP, REC and TRK + trig go on to the firmware (PAGE and the arrows of a track with one page move the pattern page the trig keys show, when the firmware gets them: see the README). YES and
 * the trig keys are stopped by the pool. */
static int32_t input(void *arg, const dk_input_event *event)
{
    (void)arg;
    frame f;
    gather(&f);
    const dk_cells cells = cells_of(&f);
    const dk_focus_sources sources = dk_focus_sources_make(&cells, 0);
    dk_route route;
    page_edit edit;
    dk_focus_route(&focus, event, &sources, &route);
    if (!route.handled)
        return event->kind == DK_INPUT_ENCODER;
    if (route.action == DK_FOCUS_CELLS_CHANGED &&
        track_cells_edit(&edit, &f.in, (uint32_t)route.arg0, route.arg1,
                         (event->flags & DK_INPUT_FLAG_FUNC) != 0))
        write(&f, &edit);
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
    dk_ui_view *view = dk_ui_view_toggle(ui, &desc);
    if (!view) /* it closed the page */
        return;
    frame f;
    gather(&f);
    const dk_cells cells = cells_of(&f);
    dk_focus_init(&focus, view);
    cells_component = dk_focus_add_cells(&focus, DK_FOCUS_NO_PAGE_KEY, &cells);
}
