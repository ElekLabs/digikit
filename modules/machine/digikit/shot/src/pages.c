#include "shot.h"
#include "shot_piece.h"
#include <dk_glyphs.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/controls/sample_viewport.h>
#include <dk/platform/playhead.h>

/* UI-only state. The existing START/END words continue through native editing;
   zoom consumes its own turn and never writes a parameter or sample epoch. */
#define PLOT_WIDTH 95u
enum {
    PLOT_TOP =
        9, /* the plot box: 95 x 31 from row 9, under the zoom readout; was from row 6 (the waveform component draws only in it) */
    PLOT_H = 31,
    LABEL_ROW =
        47, /* page 1's label row (the 6-row text box at y 47 covers rows 47..52): page 2's plot and zoom strip end just above it */
    PLOT_GAP = 1,
    ZOOM_ROWS = 9,
    ZOOM_CENTRE_X =
        67, /* the zoom readout is an odd box centred on this column of the canvas (the stock rounding of the centred pair) */
    ZOOM_W = 49,
    ZOOM_X = ZOOM_CENTRE_X - ZOOM_W / 2
};
static dk_sample_viewport viewport
    [16]; /* per track: the zoom, the scroll and the active marker (the runtime's dk_sample_viewport_*) */
static uint8_t left_range
    [16]; /* page 1 was drawn since the last page-2 draw: the next page-2 draw is an entry */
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

/* The stored word, 0 to 0x7f00 (the voices clamp a modulated one above it). */
static uint32_t word_of(int32_t raw)
{
    return raw <= 0 ? 0 : raw > 0x7f00 ? 0x7f00 : (uint32_t)raw;
}

/* PROTOTYPE (lane/xfade-look): a fake XFD, set by the story. */
uint32_t shot_look_xfd, shot_look_turning;
/* the LOOP START knob (units) and whether it was the last marker knob turned */
uint32_t shot_look_loop, shot_look_loop_turned;

static int look_loop(const dk_page_state *f)
{
    unsigned mode = unit(f->word_values[SHOT_P_PLAY]);
    return mode == 1 || mode == 2;
}

/* The pieces of the crossfade of the loop [s, e): at most half of it, and no more than lies outside it. 0 when there is none. */
/* The frame the loop goes back to: LOOP START when it lies after START, else START. */
static uint32_t look_loop_frame(uint32_t s, uint32_t e, uint32_t frames)
{
    uint32_t l = dk_frame_window_frame_of_word(frames, word_of((int32_t)shot_look_loop << 8));
    if (l <= s)
        return s;
    return l + 2 > e ? e - 2 : l;
}

/* The fade of the loop [s, e), where s is the loop start. */
static int look_fade(const dk_page_state *f, uint32_t s, uint32_t e, uint32_t frames,
                     dk_peaks_fade *out)
{
    int reverse = unit(f->word_values[SHOT_P_PLAY]) == 1;
    uint32_t n = (uint32_t)((uint64_t)((e - s) / 2) * shot_look_xfd / 127);
    uint32_t room = reverse ? frames - e : s;
    if (!look_loop(f))
        return 0;
    if (n > room)
        n = room;
    if (!n)
        return 0;
    out->reverse = reverse;
    out->in_first = reverse ? e : s - n;
    out->in_end = reverse ? e + n : s;
    out->out_first = reverse ? s : e - n;
    out->out_end = reverse ? s + n : e;
    return 1;
}

static void region_values(const dk_canvas *c, const dk_page_state *f, int active)
{
    int loop = look_loop(f);
    int turning = loop && shot_look_turning;
    /* four columns under the knobs E, F, G, H: the name on page 1's label row, the value one row above, the turned one underlined */
    text_centered(c, 27, 47, "START");
    page_number(c, 27, 41, unit(f->word_values[SHOT_P_START]),
                !turning && active == DK_RANGE_START);
    if (loop) {
        text_centered(c, 79, 47, "LOOP");
        page_number(c, 79, 41, shot_look_loop, !turning && active == DK_RANGE_LOOP);
        text_centered(c, 131, 47, "XFD");
        page_number(c, 131, 41, shot_look_xfd, turning);
    }
    text_centered(c, 185, 47, "END");
    page_number(c, 185, 41, unit(f->word_values[SHOT_P_END]), !turning && active == DK_RANGE_END);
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
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < SHOT_P_COUNT)
        return;
    left_range[f->track] = 1;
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
                              unit(f->word_values[SHOT_P_PLAY]));
    clear_cell(&grid.canvas, &cell[CELL_SLOT], SLOT_CLEAR_X, SLOT_CLEAR_W);
    {
        dk_sub_canvas slot_box =
            cell_area(&grid.canvas, &cell[CELL_SLOT], SLOT_X, DK_SLOT_WIDTH, DK_SLOT_HEIGHT);
        dk_slot_draw(&slot_box.canvas, DK_PLACE_CENTER, &dk_glyph_play_slot, slot,
                     sample_visual(ready, status), 0);
    }
}

void shot_range_init(void)
{
    for (unsigned track = 0; track < 16; track++)
        dk_sample_viewport_init(&viewport[track]);
}

void shot_range_draw(const dk_canvas *c, const dk_page_state *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < SHOT_P_COUNT)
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
       marker and brings it into view; then the active marker is the one turned last (START when both changed). */
    dk_sample_viewport_in in = {
        .frames = frames,
        .width = PLOT_WIDTH,
        .start_frame = dk_frame_window_frame_of_word(frames, word_of(f->word_values[SHOT_P_START])),
        .end_frame = dk_frame_window_frame_of_word(frames, word_of(f->word_values[SHOT_P_END]))};
    dk_sample_viewport_out view;
    /* the viewport knows two markers: while LOOP is the turned one it stands in for START, so that zooming centres on it */
    uint32_t play_start = in.start_frame;
    if (look_loop(f) && shot_look_loop_turned)
        in.start_frame = look_loop_frame(play_start, in.end_frame, frames);
    if (left_range[f->track]) {
        left_range[f->track] = 0;
        dk_sample_viewport_enter(&viewport[f->track], &in);
    }
    /* A refusal (a state that was not initialised) is logged once by the runtime and leaves a zero view: the page draws the whole sample. */
    dk_sample_viewport_sync(&viewport[f->track], &in, &view);
    uint32_t start_frame = play_start, end_frame = in.end_frame;
    unsigned ratio = view.ratio_q8;
    /* The knob of each marker steps about one column of the plot (never more than a whole unit, never less than one raw word), so zoomed in a click moves the line by about a column. The
       page sets it on every draw: the machines service forgets it with the page. The first page sets none and keeps whole units. */
    {
        uint32_t step = view.word_per_column > SHOT_UNIT_RAW ? SHOT_UNIT_RAW : view.word_per_column;
        dk_machine_page_set_turn_scale(SHOT_WAVE_SLOT_START, step);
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
    /* The markers frame the piece that plays: an END before START swaps them, and the knob that turns then moves the other line. */
    int crossed = end_frame < start_frame;
    shot_piece(&start_frame, &end_frame, frames);
    wave.start_frame = start_frame;
    wave.end_frame = end_frame;
    wave.active = (view.end_active != 0) != crossed ? DK_RANGE_END : DK_RANGE_START;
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
    uint32_t loop_frame =
        look_loop(f) ? look_loop_frame(start_frame, end_frame, frames) : start_frame;
    if (loop_frame > start_frame)
        wave.loop_frame = &loop_frame;
    if (look_loop(f) && shot_look_loop_turned && wave.active == DK_RANGE_START)
        wave.active = DK_RANGE_LOOP;
    dk_peaks_fade fade;
    if (look_fade(f, loop_frame, end_frame, frames, &fade))
        wave.fade = &fade;
    dk_waveform_draw(&plot.canvas, &wave, 0);
    region_values(c, f, wave.active);
    {
        /* PROTOTYPE: the zoom readout stands at the top, under knob C */
        dk_sub_canvas zoom_box = dk_canvas_sub(c, ZOOM_X, 0, ZOOM_W, ZOOM_ROWS - 1);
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
    dk_sample_viewport_zoom(&viewport[state->track], delta);
}
