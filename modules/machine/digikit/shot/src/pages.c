#include "shot.h"
#include <dk_glyphs.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/layout/split.h>

/* UI-only state. The existing START/END words continue through native editing;
   zoom consumes its own turn and never writes a parameter or sample epoch. */
#define PLOT_WIDTH 95u
enum {
    LABEL_ROW =
        47, /* page 1's label row (the 6-row text box at y 47 covers rows 47..52): page 2's plot and zoom strip end just above it */
    PLOT_GAP = 1,
    ZOOM_ROWS = 9,
    PLOT_ROWS = LABEL_ROW - ZOOM_ROWS - PLOT_GAP, /* the plot's rows (6 above it free) */
    ZOOM_CENTRE_X =
        67, /* the zoom readout is an odd box centred on this column of the canvas (the stock rounding of the centred pair) */
    ZOOM_W = 49,
    ZOOM_X = ZOOM_CENTRE_X - ZOOM_W / 2
};
#define ZOOM_STEPS_MAX 128    /* 16 doublings */
static int32_t page_zoom[16]; /* per track step index z: ratio 2^(z/8), one detent = one step */
static uint32_t last_start[16], last_end[16]; /* words seen at the last draw */
static uint8_t focus_end[16];                 /* the active marker is END (else START) */
static uint8_t left_range
    [16]; /* page 1 was drawn since the last page-2 draw: the next page-2 draw is an entry */
static uint32_t view_first[16], view_span[16],
    view_frames[16]; /* viewport kept per track, and the span/frames it was computed for */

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

static void region_values(const dk_canvas *c, const dk_page_state *f, int end_active)
{
    /* Names sit on page 1's label row; values one row above, centred on the names.
       The active marker's value is underlined. */
    c->text(c, 5, 47, "START");
    c->text(c, 87, 47, "END");
    page_number(c, 31, 41, unit(f->word_values[SHOT_P_START]), !end_active);
    page_number(c, 187, 41, unit(f->word_values[SHOT_P_END]), end_active);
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
    TUNE_X = DK_PARAM_KNOB_X, /* the tune knob: the stock knob box of its cell */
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
            dk_canvas_sub(&cell[0].canvas, TUNE_X, 0, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H);
        /* the service reports the step of the word (eighths of a semitone for each unit): the module has no device check */
        dk_tune_draw(&tune_box.canvas, DK_PLACE_CENTER, &dk_glyph_widget_tune,
                     ((int)unit(f->word_values[SHOT_P_PITCH]) - 64) * f->word_steps[SHOT_P_PITCH]);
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

/* Q8 ratio of zoom step z: 2^(z/8). */
static unsigned zoom_ratio(unsigned z)
{
    static const uint16_t eighth[8] = {256, 279, 304, 332, 362, 395, 431, 470};
    return (unsigned)eighth[z % 8] << (z / 8);
}

/* The DSP maps a START/END word to a frame: frames * word / 32512, word = unit << 8. */
static uint32_t word_frame(uint32_t frames, unsigned unit_value)
{
    uint32_t frame = dk_sample_view_fraction(frames, unit_value << 8, 32512);
    return frame > frames ? frames : frame;
}

void shot_range_draw(const dk_canvas *c, const dk_page_state *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < SHOT_P_COUNT)
        return;
    unsigned slot = smp_slot(f->word_values[SHOT_P_SMP]);
    dk_sample_info info;
    int ready = sample_view_update(&shot_samples, slot, &info, 1);
    uint32_t real = ready == 0 ? info.frames : 0;
    uint32_t frames =
        real ? real : 127; /* no sample: a normalized region with markers and the zero line */
    unsigned ratio = zoom_ratio(page_zoom[f->track]);
    if (real) {
        /* At most one frame per column. */
        uint32_t least = frames < PLOT_WIDTH ? frames : PLOT_WIDTH;
        uint32_t cap = dk_sample_view_fraction(frames, DK_SAMPLE_ZOOM_ONE, least);
        if (ratio > cap)
            ratio = cap;
    }
    dk_sample_view_rect plot = {0, 6, PLOT_WIDTH - 1, 36};
    unsigned bins = 0;
    const dk_sample_peak *peaks = ready == 0 ? sample_view_peaks(&shot_samples, &bins) : 0;
    unsigned start_unit = unit(f->word_values[SHOT_P_START]),
             end_unit = unit(f->word_values[SHOT_P_END]);
    uint32_t start_word = start_unit << 8, end_word = end_unit << 8;
    /* Entering the page (after page 1 was drawn, or the first draw) resets the active marker to START and
       takes the current words as seen. Then the active marker is the one turned between two page-2 draws
       (START wins when both changed). */
    int edited = 0;
    int entering =
        left_range[f->track] || !last_start[f->track]; /* stored +1: 0 means not seen yet */
    left_range[f->track] = 0;
    if (entering) {
        focus_end[f->track] = 0;
    } else {
        if (start_word + 1 != last_start[f->track]) {
            focus_end[f->track] = 0;
            edited = 1;
        } else if (end_word + 1 != last_end[f->track]) {
            focus_end[f->track] = 1;
            edited = 1;
        }
    }
    last_start[f->track] = start_word + 1;
    last_end[f->track] = end_word + 1;
    uint32_t start_frame = word_frame(frames, start_unit), end_frame = word_frame(frames, end_unit);
    uint32_t anchor = focus_end[f->track] ? end_frame : start_frame;
    uint32_t first, span;
    dk_sample_view_viewport(frames, 0, ratio, PLOT_WIDTH, &first, &span); /* span only */
    /* A zoom or a new sample keeps the active marker at its screen position (a new sample
       starts from the whole-sample view). Then an edited marker pans the view into sight. */
    if (view_frames[f->track] != frames) {
        view_first[f->track] = 0;
        view_span[f->track] = frames;
    }
    if (view_span[f->track] != span || view_frames[f->track] != frames)
        view_first[f->track] =
            dk_sample_view_zoom(frames, view_first[f->track], view_span[f->track], span, anchor);
    if (edited)
        view_first[f->track] = dk_sample_view_follow(frames, view_first[f->track], span, anchor);
    view_frames[f->track] = frames;
    view_span[f->track] = span;
    if (entering && span >= frames)
        view_first[f->track] = 0; /* 1x: fit the whole sample */
    first = view_first[f->track];
    const dk_sample_peak *window = 0;
    unsigned count = 0;
    /* A pixel that covers less than one overview bin needs the detail window; until it is ready the overview is stretched. */
    int needs_window =
        real && span < (frames + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS * PLOT_WIDTH;
    if (needs_window)
        window =
            sample_view_window(&shot_samples, slot, info.token, first, span, PLOT_WIDTH, &count);
    const dk_sample_peak *prev = 0;
    uint32_t pfirst = 0, pspan = 0;
    unsigned pcols = 0;
    /* Exact window not ready: keep drawing the last ready one (rescaled) where it covers the viewport. */
    if (real && !window)
        prev = sample_view_last_window(&shot_samples, slot, info.token, &pfirst, &pspan, &pcols);
    dk_sample_view_draw_detail(c, plot, frames, first, span, peaks, bins, window, count, prev,
                               pfirst, pspan, pcols, start_frame, end_frame, 2048);
    region_values(c, f, focus_end[f->track]);
    {
        /* the strip under the plot holds the zoom readout; an odd box centred on column 67 keeps the stock rounding of the centred pair */
        const int32_t sizes[2] = {PLOT_ROWS, ZOOM_ROWS};
        dk_sub_canvas part[2];
        dk_layout_rows_sized(c, 2, PLOT_GAP, sizes, part);
        dk_sub_canvas zoom_box = dk_canvas_sub(&part[1].canvas, ZOOM_X, 0, ZOOM_W, ZOOM_ROWS);
        /* A backing that cannot serve a window (a missing implementation, logged by the samples service) says so in the readout's place instead of drawing a flat line. */
        if (needs_window && sample_view_window_failed(&shot_samples)) {
            const dk_canvas *z = &zoom_box.canvas;
            z->text(z, (ZOOM_W - z->text_width(z, "NO DETAIL")) / 2, (ZOOM_ROWS - 6) / 2,
                    "NO DETAIL");
        } else {
            dk_zoom_draw(&zoom_box.canvas, DK_PLACE_CENTER, &dk_glyph_play_zoom, ratio, 0);
        }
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
    int next = page_zoom[state->track] + delta;
    page_zoom[state->track] = next < 0 ? 0 : next > ZOOM_STEPS_MAX ? ZOOM_STEPS_MAX : next;
}
