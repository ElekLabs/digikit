/* mantra_page: see mantra_page.h. `dk_focus` turns the cells and shows their pages and values. */
#include "mantra_page.h"

#include <dk/ui/controls/focus.h>
#include <dk/ui/ui.h>
#include <dk_glyphs.h>

#include "../mantra.h"
#include "mantra_cells.h"
#include "mantra_steps.h"
#include "page_title.h"
#include "../settings/track_settings.h"

/* Stock parameter page pixels (finding 203 section 7). */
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

/* The selected track, for one frame or input. */
typedef struct frame {
    track_input in;
    track_setting setting;
    uint32_t revision;
} frame;

/* Read the revision before the setting. A change between them makes the next write stale. */
static void read_frame(frame *f)
{
    const int32_t track = dk_selected_track();
    f->in = (track_input){
        .generator_at = script_store_at, .generator_count = script_store_count(), .track = -1};
    if (track < 0 || (uint32_t)track >= mantra_voice_track_count())
        return;
    f->revision = track_settings_track_revision((uint32_t)track);
    track_settings_read((uint32_t)track, &f->setting);
    f->in.track = track;
    f->in.setting = &f->setting;
    f->in.taken = (mantra_taken_tracks() >> track) & 1u;
    f->in.length = mantra_voice_track_length((uint32_t)track);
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

static void show_cell(dk_param_cell *to, const track_cell_face *face, uint32_t selected,
                      char text[DK_PARAM_TEXT_MAX + 1])
{
    *to = dk_param_cell_make(face->label, NULL, face->value, face->min, face->max);
    (void)page_title_append_capitals(text, 0, DK_PARAM_TEXT_MAX + 1u, face->text);
    to->value_text = text;
    to->selected = selected;
    if (!face->toggle)
        return;
    /* The switch glyph has states. Each state is 256 knob units. */
    to->glyph = &dk_glyph_widget_switch;
    to->value = face->value * STATE_UNIT;
    to->max = face->max * STATE_UNIT;
}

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

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    frame f;
    char title[PAGE_TITLE_MAX];
    read_frame(&f);
    page_title_make(title, &f.in);
    const dk_sub_canvas strip =
        dk_canvas_sub(canvas, 0, 0, (int32_t)canvas->width, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&strip.canvas, title, NULL);
    draw_knobs(canvas, &f.in);
    draw_dots(canvas, &f.in);
    if (f.in.track < 0)
        return;
    uint8_t trigs[GENERATOR_MASK_BYTES];
    if (!mantra_voice_track_trigs((uint32_t)f.in.track, trigs))
        return; /* No row, as with an unknown length. */
    uint8_t mask[GENERATOR_MASK_BYTES];
    uint32_t pass;
    (void)mantra_current_steps((uint32_t)f.in.track, &pass, mask);
    const mantra_steps steps = mantra_steps_make(&f.in);
    mantra_steps_draw(canvas, &steps, mask, trigs);
}

/* A Freeze stores off first, and mutes only when that write succeeded. The track is still
 * active then, and a later tick releases it. */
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

/* `dk_focus` uses the encoders, LEFT and RIGHT. The pool decides for the other keys. */
static int32_t input(void *arg, const dk_input_event *event)
{
    (void)arg;
    frame f;
    read_frame(&f);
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
    if (!view) /* The toggle closed the page. */
        return;
    frame f;
    read_frame(&f);
    const dk_cells cells = cells_of(&f);
    dk_focus_init(&focus, view);
    cells_component = dk_focus_add_cells(&focus, DK_FOCUS_NO_PAGE_KEY, &cells);
}
