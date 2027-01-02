#include "shot.h"
#include "shot_piece.h"
#include "shot_play.h"
#include <dk_glyphs.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/controls/sample_viewport.h>
#include <dk/platform/playhead.h>
#include <dk/sample/loop_piece.h>

/* UI-only state. The words continue through native editing;
   zoom consumes its own turn and never writes a parameter or sample epoch. */
#define PLOT_WIDTH 95u
enum {
    PLOT_TOP =
        9, /* the plot box: 95 x 31 from row 9, under the zoom readout (the waveform component draws only in it) */
    PLOT_H = 31,
    LABEL_ROW = 47, /* page 1's label row (the 6-row text box at y 47 covers rows 47..52) */
    ZOOM_ROWS = 8,
    ZOOM_CENTRE_X =
        67, /* the zoom readout is an odd box centred on this column of the canvas, under knob C */
    ZOOM_W = 49,
    ZOOM_X = ZOOM_CENTRE_X - ZOOM_W / 2,
    /* the four values under the plot: the centre of each, doubled, under knobs E to H */
    VALUE_START = 27,
    VALUE_LOOP = 79,
    VALUE_XFD = 131,
    VALUE_END = 185
};
/* Per track: the runtime's zoom and scroll, and what the last draw saw. */
typedef struct wave_track {
    dk_sample_viewport viewport; /* the zoom, the scroll and the active marker */
    uint32_t frame[3];           /* the frames of the markers, in the order of dk_range_mark */
    uint8_t left;        /* page 1 was drawn since the last page-2 draw: the next is an entry */
    uint8_t xfd;         /* XFD in units */
    uint8_t fade_turned; /* XFD was turned after the last marker */
} wave_track;
static wave_track tracks[16];
/* Pixel width of a string in the firmware's proportional font. Measured from the DN2 1.12
   framebuffer: 1 px between glyphs. Replace it with a firmware-centred text call on the
   canvas (planned SDK change). */
static int text_width(const char *s)
{
    int width = 0, n = 0;
    for (; *s; s++, n++)
        width += *s == 'T' || *s == 'x' || *s == '1' ? 3 : *s == 'M' ? 5 : *s == '.' ? 1 : 4;
    return n ? width + n - 1 : 0;
}

/* Draws s centred on centre2 / 2 (doubled coordinate, so half pixels work), rounding down. */
static void text_centered(const dk_canvas *canvas, int centre2, int y, const char *s)
{
    int w = text_width(s);
    int left = (centre2 - (w ? w - 1 : 0)) / 2;
    canvas->text(canvas, left, y, s);
}

/* The underline sits on the label row, just under the value row (the 6-row text box at y 41 covers rows 41..46). */
static void page_number(const dk_canvas *canvas, int centre2, int y, unsigned value, int underline)
{
    char text[12];
    char *at = text + sizeof(text) - 1;
    *at = 0;
    do {
        *--at = (char)('0' + value % 10);
        value /= 10;
    } while (value);
    text_centered(canvas, centre2, y, at);
    if (underline) {
        int w = text_width(at);
        int left = (centre2 - (w ? w - 1 : 0)) / 2;
        canvas->fill_rect(canvas, left, LABEL_ROW, left + w - 1, LABEL_ROW, 1);
    }
}

static unsigned unit(int32_t raw)
{
    unsigned value = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return value > 127 ? 127 : value;
}

/* The slot a SMP word selects: the voices clamp a modulated word above the last slot to it. */
static unsigned smp_slot(int32_t raw)
{
    unsigned value = unit(raw);
    return value > 15 ? 15 : value;
}

static void value(const dk_canvas *canvas, int centre2, const char *name, unsigned v, int underline)
{
    text_centered(canvas, centre2, LABEL_ROW, name);
    page_number(canvas, centre2, 41, v, underline);
}

/* Names sit on page 1's label row, values one row above, each under its knob. The value of the knob turned last is underlined. LOOP and XFD are shown for a loop that uses
   them. */
static void region_values(const dk_canvas *c, const dk_page_state *f, int loop, int active,
                          int fade_turned)
{
    value(c, VALUE_START, "START", unit(f->word_values[SHOT_P_START]),
          !fade_turned && active == DK_RANGE_START);
    if (loop) {
        value(c, VALUE_LOOP, "LOOP", unit(f->word_values[SHOT_P_LOOP]),
              !fade_turned && active == DK_RANGE_LOOP);
        value(c, VALUE_XFD, "XFD", unit(f->word_values[SHOT_P_XFD]), fade_turned);
    }
    value(c, VALUE_END, "END", unit(f->word_values[SHOT_P_END]),
          !fade_turned && active == DK_RANGE_END);
}

static dk_slot_state sample_visual(int ready, int status)
{
    return ready == 0                   ? DK_SLOT_READY
           : status == DK_SAMPLE_UNUSED ? DK_SLOT_EMPTY
           : status < 0                 ? DK_SLOT_MISSING
                                        : DK_SLOT_LOADING;
}

/* The overlay canvas holds the stock knob grid (finding 203 section 7): cell k is a box of `dk_layout_knob_grid`, the first one column left of the canvas. The glyphs this page
   replaces sit in their stock sprite places inside those boxes (measured, in columns and rows from the cell's box), and the rows they clear are the sprite rows of a cell. */
enum {
    GRID_LEFT = -1, /* the grid's first column, from the canvas's left */
    CELL_PLAY =
        1, /* the cells whose stock glyphs are replaced: the first (A), PLAY (B) and SLOT (D) */
    CELL_SLOT = 3,
    TUNE_X = DK_KNOB_BOX_X, /* the tune knob: the stock knob box of its cell */
    TUNE_CLEAR_X =
        1, /* the columns each replaced glyph clears, from its cell's box (cell widths less the columns kept) */
    TUNE_CLEAR_W = DK_PARAM_CELL_W - 2,
    PLAY_X = 4, /* the loop mark's left column and centre row in its cell (measured) */
    PLAY_Y = 7,
    PLAY_CLEAR_X = -1,
    PLAY_CLEAR_W = DK_PARAM_CELL_W - 1,
    SLOT_X = -1, /* the slot sprite, one column left of its cell's box */
    SLOT_CLEAR_X = -1,
    SLOT_CLEAR_W = DK_PARAM_CELL_W - 2,
    CLEAR_ROWS =
        DK_PARAM_TEXT_Y + 1 /* the rows a replaced glyph clears: down to the label's first row */
};

/* The box of `cell`'s sprite rows at columns x..x+w-1 of the cell's box, made from the grid that holds the cell: a column left of the cell (x = -1) lies in the grid, where the
   cell's own box would cut it. */
static dk_sub_canvas cell_area(const dk_canvas *grid, const dk_sub_canvas *cell, int x, int w,
                               int h)
{
    return dk_canvas_sub(grid, cell->x + x, cell->y, w, h);
}

/* Clears the sprite rows of `cell` at columns x..x+w-1 of the cell's box. */
static void clear_cell(const dk_canvas *grid, const dk_sub_canvas *cell, int x, int w)
{
    dk_sub_canvas area = cell_area(grid, cell, x, w, CLEAR_ROWS);
    area.canvas.fill_rect(&area.canvas, 0, 0, w - 1, CLEAR_ROWS - 1, 0);
}

void shot_controls_draw(const dk_canvas *c, const dk_page_state *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count <= SHOT_P_XFD)
        return;
    tracks[f->track].left = 1;
    unsigned slot = smp_slot(f->word_values[SHOT_P_SMP]);
    dk_sample_info info;
    int ready = sample_view_update(&shot_samples, slot, &info, 0);
    int status = ready == 0 ? DK_SAMPLE_READY : sample_view_status(&shot_samples, slot);
    dk_sub_canvas grid = dk_layout_inset(c, GRID_LEFT, 0, 0, 0);
    dk_sub_canvas cell[CELL_SLOT + 1];
    dk_layout_knob_grid(&grid.canvas, 0, CELL_SLOT + 1, cell);
    /* Only top A/B/D glyph rectangles are replaced. Native labels, E/H
       encoders and the separate physical LEV fader stay untouched. */
    clear_cell(&grid.canvas, &cell[0], TUNE_CLEAR_X, TUNE_CLEAR_W);
    {
        dk_sub_canvas tune_box =
            dk_canvas_sub(&cell[0].canvas, TUNE_X, 0, DK_KNOB_BOX_W, DK_KNOB_BOX_H);
        /* the service reports the step of the word (eighths of a semitone for each unit): the module has no device check */
        int eighths = ((int)unit(f->word_values[SHOT_P_PITCH]) - 64) * f->word_steps[SHOT_P_PITCH];
        dk_tune_draw(&tune_box.canvas, DK_PLACE_CENTER, &dk_glyph_widget_tune, eighths);
        /* a pitch between whole semitones is marked by a dot in the bottom-left corner of the knob box, outside its ring (digikit's own: the stock tune knob draws none) */
        if (eighths % 8)
            tune_box.canvas.fill_rect(&tune_box.canvas, SHOT_TUNE_DOT_X, SHOT_TUNE_DOT_Y,
                                      SHOT_TUNE_DOT_X, SHOT_TUNE_DOT_Y, 1);
    }
    clear_cell(&grid.canvas, &cell[CELL_PLAY], PLAY_CLEAR_X, PLAY_CLEAR_W);
    dk_sample_view_play_glyph(&cell[CELL_PLAY].canvas, PLAY_X, PLAY_Y,
                              shot_play_shown(shot_play_of(unit(f->word_values[SHOT_P_PLAY]))));
    clear_cell(&grid.canvas, &cell[CELL_SLOT], SLOT_CLEAR_X, SLOT_CLEAR_W);
    {
        dk_sub_canvas slot_box =
            cell_area(&grid.canvas, &cell[CELL_SLOT], SLOT_X, DK_SLOT_WIDTH, DK_SLOT_HEIGHT);
        dk_slot_draw(&slot_box.canvas, DK_PLACE_CENTER, &dk_glyph_play_slot, slot,
                     sample_visual(ready, status), 0);
    }
}

/* The stored word, 0 to 0x7f00 (the voices clamp a modulated one above it). */
static uint32_t word_of(int32_t raw)
{
    return raw <= 0 ? 0 : raw > 0x7f00 ? 0x7f00 : (uint32_t)raw;
}

void shot_range_init(void)
{
    for (unsigned track = 0; track < 16; track++)
        dk_sample_viewport_init(&tracks[track].viewport);
}

void shot_range_draw(const dk_canvas *c, const dk_page_state *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count <= SHOT_P_XFD)
        return;
    unsigned slot = smp_slot(f->word_values[SHOT_P_SMP]);
    dk_sample_info info;
    int ready = sample_view_update(&shot_samples, slot, &info, 1);
    int status = ready == 0 ? DK_SAMPLE_READY : sample_view_status(&shot_samples, slot);
    uint32_t real = ready == 0 ? info.frames : 0;
    uint32_t frames =
        real ? real : 127; /* no sample: a normalized region with markers and the zero line */
    dk_sub_canvas plot = dk_canvas_sub(c, 0, PLOT_TOP, (int32_t)PLOT_WIDTH, PLOT_H);
    unsigned bins = 0;
    const dk_sample_peak *peaks = ready == 0 ? sample_view_peaks(&shot_samples, &bins) : 0;
    /* The markers are frames of the whole stored word, so a fine word (a click of a zoomed knob) moves them. Entering the page (after page 1 was drawn) makes START the active
       marker and brings it into view; then the active marker is the one turned last. */
    wave_track *track = &tracks[f->track];
    dk_sample_viewport_in in = {.frames = frames,
                                .width = PLOT_WIDTH,
                                .start_frame = shot_frame_of(f->word_values[SHOT_P_START], frames),
                                .end_frame = shot_frame_of(f->word_values[SHOT_P_END], frames)};
    /* The markers frame the piece that plays: an END before START swaps them, and the knob that turns then moves the other line. */
    uint32_t start_frame = in.start_frame, end_frame = in.end_frame;
    int crossed = end_frame < start_frame;
    shot_piece(&start_frame, &end_frame, frames);
    unsigned play = shot_play_of(unit(f->word_values[SHOT_P_PLAY]));
    int loop = shot_play_uses_loop_points(play);
    unsigned xfd = unit(f->word_values[SHOT_P_XFD]);
    shot_loop_words words = shot_loop_words_of(play, word_of(f->word_values[SHOT_P_LOOP]),
                                               word_of(f->word_values[SHOT_P_XFD]));
    dk_loop_input input = {.start = start_frame,
                           .end = end_frame,
                           .loop = shot_frame_of((int32_t)words.loop, frames),
                           .frames = frames,
                           .least = shot_least(frames),
                           .amount = words.fade,
                           .reverse = shot_play_reverses(play)};
    dk_loop_piece piece = dk_loop_piece_of(&input);
    uint32_t loop_frame = loop ? piece.first : start_frame;
    /* the loop start before the other two: a change of START or END in the same draw goes first */
    dk_sample_viewport_loop(&track->viewport, loop_frame);
    dk_sample_viewport_out view;
    int entry = track->left;
    if (entry) {
        track->left = 0;
        dk_sample_viewport_enter(&track->viewport, &in);
    }
    /* A refusal (a state that was not initialised) is logged once by the runtime and leaves a zero view: the page draws the whole sample. */
    dk_sample_viewport_sync(&track->viewport, &in, &view);
    /* XFD is underlined from its turn until a marker moves */
    if (entry || in.start_frame != track->frame[DK_RANGE_START] ||
        in.end_frame != track->frame[DK_RANGE_END] || loop_frame != track->frame[DK_RANGE_LOOP])
        track->fade_turned = 0;
    else if (loop && xfd != track->xfd)
        track->fade_turned = 1;
    track->frame[DK_RANGE_START] = in.start_frame;
    track->frame[DK_RANGE_END] = in.end_frame;
    track->frame[DK_RANGE_LOOP] = loop_frame;
    track->xfd = (uint8_t)xfd;
    unsigned ratio = view.ratio_q8;
    /* The knob of each marker steps about one column of the plot (never more than a whole unit, never less than one raw word), so zoomed in a click moves the line by about a column. The
       page sets it on every draw: the machines service forgets it with the page. The first page sets none and keeps whole units. */
    {
        uint32_t step = view.word_per_column > SHOT_UNIT_RAW ? SHOT_UNIT_RAW : view.word_per_column;
        dk_machine_page_set_turn_scale(SHOT_WAVE_SLOT_START, step);
        dk_machine_page_set_turn_scale(SHOT_WAVE_SLOT_LOOP, step);
        dk_machine_page_set_turn_scale(SHOT_WAVE_SLOT_END, step);
    }
    const dk_sample_peak *window = 0;
    unsigned count = 0;
    /* A pixel that covers less than one overview bin needs the detail window; until it is ready the overview is stretched. */
    int needs_window = real && view.window.span < (frames + DK_SAMPLE_PEAK_BINS - 1) /
                                                      DK_SAMPLE_PEAK_BINS * PLOT_WIDTH;
    if (needs_window)
        window = sample_view_window(&shot_samples, slot, info.token, view.window.first,
                                    view.window.span, PLOT_WIDTH, &count);
    const dk_sample_peak *prev = 0;
    uint32_t pfirst = 0, pspan = 0;
    unsigned pcols = 0;
    /* Exact window not ready: keep drawing the last ready one (rescaled) where it covers the viewport. */
    if (real && !window)
        prev = sample_view_last_window(&shot_samples, slot, info.token, &pfirst, &pspan, &pcols);
    dk_waveform_view wave = dk_waveform_view_make();
    /* No sample and a sample still loading draw no peaks (never a transient answer as data); a backing that cannot serve a window says so, until a window answers. */
    wave.status = sample_visual(ready, status) == DK_SLOT_LOADING ? DK_WAVEFORM_LOADING
                  : ready                                         ? DK_WAVEFORM_EMPTY
                  : needs_window && !window && sample_view_window_failed(&shot_samples)
                      ? DK_WAVEFORM_NO_DETAIL
                      : DK_WAVEFORM_READY;
    wave.frames = frames;
    wave.window = view.window;
    wave.start_frame = start_frame;
    wave.end_frame = end_frame;
    wave.active = view.end_active == DK_RANGE_LOOP    ? DK_RANGE_LOOP
                  : (view.end_active != 0) != crossed ? DK_RANGE_END
                                                      : DK_RANGE_START;
    /* a loop that begins at START looks as two markers */
    if (loop_frame > start_frame)
        wave.loop_frame = &loop_frame;
    /* the two pieces of the fade, each at its full height beside the marker it belongs to */
    dk_peaks_hatch hatches[2];
    if (loop && piece.fade) {
        int32_t side = input.reverse ? DK_PEAKS_SIDE_FIRST : DK_PEAKS_SIDE_END;
        hatches[0] = (dk_peaks_hatch){piece.in_first, piece.in_first + piece.fade, side};
        hatches[1] = (dk_peaks_hatch){piece.out_first, piece.out_first + piece.fade, side};
        wave.hatches = hatches;
        wave.hatch_count = 2;
    }
    wave.overview = peaks;
    wave.bins = bins;
    wave.exact = window;
    wave.exact_cols = count;
    wave.held = prev;
    wave.held_first = pfirst;
    wave.held_span = pspan;
    wave.held_cols = pcols;
    uint32_t sounding_at = 0, sounding_slot = 0;
    /* only the sample the voice plays (its pool entry, the one it latched at note-on: a p-locked or modulated SMP and the fallback to the nearest published entry included), and only between
       the markers: the cursor of a note inside START and END */
    if (dk_playhead_position(f->track, &sounding_at, &sounding_slot) == 1 &&
        sounding_slot == slot && sounding_at >= start_frame && sounding_at <= end_frame)
        wave.playhead = &sounding_at;
    dk_waveform_draw(&plot.canvas, &wave, 0);
    region_values(c, f, loop, wave.active, track->fade_turned);
    {
        dk_sub_canvas zoom_box = dk_canvas_sub(c, ZOOM_X, 0, ZOOM_W, ZOOM_ROWS);
        dk_zoom_draw(&zoom_box.canvas, DK_PLACE_CENTER, &dk_glyph_play_zoom, ratio, 0);
    }
}

void shot_range_input(const dk_input_event *event, const dk_page_state *state)
{
    if (event->kind != DK_INPUT_ENCODER || state->track >= 16 || event->control != 0)
        return;
    int delta = event->delta;
    if (delta < -16)
        delta = -16;
    if (delta > 16)
        delta = 16;
    dk_sample_viewport_zoom(&tracks[state->track].viewport, delta);
}
