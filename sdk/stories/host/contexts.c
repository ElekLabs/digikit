/* The Contexts gallery: a few standard contexts (a parameter cell, a list row, a settings row, a title bar, a hint strip), each a tiny layout over the stock styles with a slot where
   a widget goes, and every widget sample drawn in every context where it fits. Nothing is listed by hand per pair:
   - the samples come from the glyph set (`dk_story_glyph_list`): the first value glyph of each category (`value_glyph`), the first states glyph of each category (a switch or check),
     the first icon family of three or more static glyphs (`choice_icon`), a status glyph (`indicator`), the slot and the zoom;
   - a sample goes into a context when its extent, from the glyph's size (the slot and the zoom from their own metrics), is not larger than the context's slot, so a 17 pixel knob
     does not go into a 7 pixel title bar. A widget declares nothing;
   - the tiles of a context fill the screen row by row, and the context has as many pages (stories) as its fitting samples need.
   Host only; the guard of the runner (counted boxes) fails a page that cuts anything. */
#include <stdio.h>
#include <string.h>
#include <dk/ui/ui.h>
#include "contexts.h"

enum {
    SAMPLES_MAX = 48,
    OPTIONS_MAX = 8,
    PAGES_MAX = 32,
    TILE_GAP = 1,
    TEXT_CHARS_ZOOM = 5 /* the longest zoom text, "x512" and "xMAX", in characters */
};

typedef enum sample_kind { S_VALUE, S_TOGGLE, S_CHOICE, S_INDICATOR, S_SLOT, S_ZOOM } sample_kind;

typedef struct sample {
    sample_kind kind;
    const char *label; /* the glyph id, or the options' family */
    const dk_glyph *glyph;
    const dk_glyph *options[OPTIONS_MAX];
    unsigned count;
    int32_t w, h; /* the extent of the widget */
} sample;

typedef enum context_id {
    C_PARAM_CELL,
    C_LIST_ROW,
    C_SETTINGS_ROW,
    C_TITLE_BAR,
    C_HINT_STRIP,
    C_COUNT
} context_id;

typedef struct context {
    const char *name;
    const char *caption;
} context;

static const context contexts[C_COUNT] = {
    {"parameter-cell", "a parameter cell: the knob box over its label"},
    {"list-row", "a list row: the icon slot beside the text"},
    {"settings-row", "a settings row: the label and the value column"},
    {"title-bar", "a title bar: the end of the inverted bar"},
    {"hint-strip", "a hint strip: the end of the strip"},
};

/* The size of the slot of a context: from the metrics of the style it lays out. */
static void slot_size(context_id c, int32_t *w, int32_t *h)
{
    switch (c) {
    case C_PARAM_CELL:
        *w = DK_PARAM_CELL_W;
        *h = DK_KNOB_BOX_H;
        break;
    case C_LIST_ROW:
        *w = DK_SELECTION_ICON_SIZE;
        *h = DK_SELECTION_ICON_SIZE;
        break;
    case C_SETTINGS_ROW:
        *w = DK_LIST_SETTINGS_BAR_W - DK_LIST_SETTINGS_VALUE_X;
        *h = DK_LIST_SETTINGS_BAR_H;
        break;
    case C_TITLE_BAR:
        *w = DK_STRIP_TITLE_BAR_H;
        *h = DK_STRIP_TITLE_BAR_H;
        break;
    default:
        *w = DK_STRIP_HINT_H;
        *h = DK_STRIP_HINT_H;
        break;
    }
}

/* The size of a tile of a context (a full-width one is as wide as the page). */
static void tile_size(context_id c, int32_t page_w, int32_t *w, int32_t *h)
{
    switch (c) {
    case C_PARAM_CELL:
        *w = DK_PARAM_CELL_W;
        *h = DK_PARAM_ROW_H;
        break;
    case C_LIST_ROW:
        *w = DK_LIST_SETTINGS_BAR_W;
        *h = DK_LIST_SETTINGS_BAR_H;
        break;
    case C_SETTINGS_ROW:
        *w = DK_LIST_SETTINGS_BAR_W;
        *h = DK_LIST_SETTINGS_BAR_H;
        break;
    case C_TITLE_BAR:
        *w = page_w;
        *h = DK_STRIP_TITLE_BAR_H;
        break;
    default:
        *w = page_w;
        *h = DK_STRIP_HINT_H;
        break;
    }
}

/* The slot box of a context inside its tile, and whether it is cleared first (the bars are inverted or ruled). */
static dk_sub_canvas slot_box(context_id c, const dk_canvas *tile, int clear)
{
    int32_t w, h;
    dk_sub_canvas box;
    slot_size(c, &w, &h);
    switch (c) {
    case C_PARAM_CELL:
        box = dk_canvas_sub(tile, 0, 0, w, h);
        break;
    case C_LIST_ROW:
        box = dk_canvas_sub(tile, DK_SELECTION_ICON_X, DK_SELECTION_ICON_Y, w, h);
        break;
    case C_SETTINGS_ROW:
        box = dk_canvas_sub(tile, DK_LIST_SETTINGS_VALUE_X, 0, w, h);
        break;
    default:
        box = dk_canvas_sub(tile, (int32_t)tile->width - w, 0, w, h);
        break;
    }
    if (clear && box.canvas.fill_rect)
        box.canvas.fill_rect(&box.canvas, 0, 0, w - 1, h - 1, 0);
    return box;
}

/* The chrome of a context: the stock components around the slot. */
static void chrome(context_id c, const dk_canvas *tile)
{
    switch (c) {
    case C_PARAM_CELL:
        dk_param_text(tile, DK_PARAM_TEXT_Y, "NAME");
        break;
    case C_LIST_ROW: {
        dk_selection_row_style s = dk_selection_row_style_stock();
        s.text_x = s.text_x_icon;
        dk_selection_row_draw(tile, 0, "NAME", 0, &s);
        break;
    }
    case C_SETTINGS_ROW: {
        const dk_selection_row_style s = dk_selection_row_style_stock();
        dk_selection_row_draw_value(tile, 0, "NAME", 0, 0, &s);
        break;
    }
    case C_TITLE_BAR:
        dk_title_bar_draw(tile, "TITLE", 0);
        break;
    default:
        dk_hint_strip_draw(tile, "NO: BACK", 0);
        break;
    }
}

static int clears_slot(context_id c)
{
    return c == C_TITLE_BAR || c == C_HINT_STRIP;
}

static const char *group_end(const char *id)
{
    const char *slash = strchr(id, '/');
    return slash ? slash : id + strlen(id);
}

static int same_group(const char *a, const char *b)
{
    const char *ea = group_end(a), *eb = group_end(b);
    return ea - a == eb - b && !strncmp(a, b, (size_t)(ea - a));
}

static void set_extent(sample *s)
{
    switch (s->kind) {
    case S_SLOT:
        s->w = DK_SLOT_WIDTH;
        s->h = DK_SLOT_HEIGHT;
        break;
    case S_ZOOM:
        s->w = s->glyph->w + DK_ZOOM_GAP +
               TEXT_CHARS_ZOOM * (dk_font_char_width(0, '0') + DK_FONT_SMALL_SPACING) -
               DK_FONT_SMALL_SPACING;
        s->h = s->glyph->h;
        break;
    case S_CHOICE: {
        const dk_glyph *g = s->options[s->count > 1 ? 1 : 0];
        s->w = g->w;
        s->h = g->h;
        break;
    }
    default:
        s->w = s->glyph->w;
        s->h = s->glyph->h;
        break;
    }
}

/* The samples of the glyph set, in the order of the set. */
static unsigned collect(sample out[SAMPLES_MAX])
{
    unsigned n = 0, total, i, j;
    const dk_story_glyph_entry *all = dk_story_glyph_list(&total);
    const dk_glyph *g;
    for (i = 0; i < total && n < SAMPLES_MAX;
         i++) { /* the first glyph of a kind in each category */
        const dk_glyph *glyph = all[i].glyph;
        sample_kind kind;
        int seen = 0;
        if (!strncmp(all[i].id, "fonts/", 6) ||
            (glyph->kind != DK_GLYPH_KIND_VALUE && glyph->kind != DK_GLYPH_KIND_STATES))
            continue;
        kind = glyph->kind == DK_GLYPH_KIND_VALUE ? S_VALUE : S_TOGGLE;
        for (j = 0; j < n; j++)
            seen |= out[j].kind == kind && same_group(out[j].label, all[i].id);
        if (seen)
            continue;
        memset(&out[n], 0, sizeof out[n]);
        out[n].kind = kind;
        out[n].label = all[i].id;
        out[n].glyph = glyph;
        set_extent(&out[n++]);
    }
    for (i = 0; i < total && n < SAMPLES_MAX;
         i++) { /* the first family of three or more static icons */
        unsigned count = 0, k;
        if (!strncmp(all[i].id, "fonts/", 6) || !strncmp(all[i].id, "brand/", 6) ||
            (i > 0 && same_group(all[i - 1].id,
                                 all[i].id))) /* the logos are sizes of one picture, not a choice */
            continue;
        for (k = i; k < total && same_group(all[k].id, all[i].id); k++)
            count += all[k].glyph->kind == DK_GLYPH_KIND_STATIC;
        if (count < 3)
            continue;
        memset(&out[n], 0, sizeof out[n]);
        out[n].kind = S_CHOICE;
        out[n].label = all[i].id;
        for (k = i; k < total && same_group(all[k].id, all[i].id) && out[n].count < OPTIONS_MAX;
             k++)
            if (all[k].glyph->kind == DK_GLYPH_KIND_STATIC)
                out[n].options[out[n].count++] = all[k].glyph;
        out[n].glyph = out[n].options[0];
        set_extent(&out[n++]);
        break;
    }
    for (i = 0; i < total && n < SAMPLES_MAX;
         i++) /* an indicator: the first glyph of the status category */
        if (!strncmp(all[i].id, "status/", 7)) {
            memset(&out[n], 0, sizeof out[n]);
            out[n].kind = S_INDICATOR;
            out[n].label = all[i].id;
            out[n].glyph = all[i].glyph;
            set_extent(&out[n++]);
            break;
        }
    if (n + 2 <= SAMPLES_MAX && (g = dk_story_glyph("play/slot")) != 0) {
        memset(&out[n], 0, sizeof out[n]);
        out[n].kind = S_SLOT;
        out[n].label = "play/slot";
        out[n].glyph = g;
        set_extent(&out[n++]);
    }
    if (n + 1 <= SAMPLES_MAX && (g = dk_story_glyph("play/zoom")) != 0) {
        memset(&out[n], 0, sizeof out[n]);
        out[n].kind = S_ZOOM;
        out[n].label = "play/zoom";
        out[n].glyph = g;
        set_extent(&out[n++]);
    }
    return n;
}

/* The samples that fit the slot of context `c`: the extent of the widget is not larger than the slot. */
static unsigned fitting(context_id c, const sample *all, unsigned n, const sample *out[SAMPLES_MAX])
{
    int32_t w, h;
    unsigned i, k = 0;
    slot_size(c, &w, &h);
    for (i = 0; i < n; i++)
        if (all[i].w <= w && all[i].h <= h)
            out[k++] = &all[i];
    return k;
}

/* The tiles of a context on a page: columns and rows, at least one each. */
static void grid(context_id c, unsigned page_w, unsigned page_h, unsigned *cols, unsigned *rows)
{
    int32_t w, h;
    tile_size(c, (int32_t)page_w, &w, &h);
    *cols = (page_w + TILE_GAP) / (unsigned)(w + TILE_GAP);
    *rows = (page_h + TILE_GAP) / (unsigned)(h + TILE_GAP);
    if (!*cols)
        *cols = 1;
    if (!*rows)
        *rows = 1;
}

static void widget(const sample *s, const dk_canvas *slot)
{
    switch (s->kind) {
    case S_VALUE:
        dk_value_glyph_draw(slot, DK_PLACE_CENTER, s->glyph, 64, 0, 127);
        break;
    case S_TOGGLE:
        dk_value_glyph_draw(slot, DK_PLACE_CENTER, s->glyph, 256, 0,
                            256 * (s->glyph->frame_count > 1 ? s->glyph->frame_count - 1 : 1));
        break;
    case S_CHOICE:
        dk_choice_icon_draw(slot, DK_PLACE_CENTER, s->options, s->count, 1);
        break;
    case S_INDICATOR:
        dk_indicator_draw(slot, DK_PLACE_CENTER, s->glyph, 1, 2);
        break;
    case S_SLOT:
        dk_slot_draw(slot, DK_PLACE_CENTER, s->glyph, 3, DK_SLOT_READY, 0);
        break;
    default:
        dk_zoom_draw(slot, DK_PLACE_CENTER, s->glyph, 362, 0);
        break;
    }
}

static const char *kind_name(sample_kind k)
{
    static const char *const names[] = {"value glyph", "toggle", "choice icon",
                                        "indicator",   "slot",   "zoom"};
    return names[k];
}

const dk_gallery_story *dk_gallery_list(unsigned width, unsigned height, unsigned *count)
{
    static dk_gallery_story list[PAGES_MAX];
    static char names[PAGES_MAX][48], descs[PAGES_MAX][400];
    sample all[SAMPLES_MAX];
    const sample *fit[SAMPLES_MAX];
    unsigned n = collect(all), total = 0, c;
    for (c = 0; c < C_COUNT; c++) {
        unsigned cols, rows, cap, k = fitting((context_id)c, all, n, fit), page;
        grid((context_id)c, width, height, &cols, &rows);
        cap = cols * rows;
        for (page = 0; page * cap < k && total < PAGES_MAX; page++, total++) {
            unsigned i, end = (page + 1) * cap < k ? (page + 1) * cap : k;
            size_t used;
            snprintf(names[total], sizeof names[total], "contexts-%s-%u", contexts[c].name,
                     page + 1);
            used = (size_t)snprintf(descs[total], sizeof descs[total],
                                    "%s; in the order of the tiles:", contexts[c].caption);
            for (i = page * cap; i < end && used < sizeof descs[total]; i++)
                used += (size_t)snprintf(descs[total] + used, sizeof descs[total] - used,
                                         " %s (%s)%s", fit[i]->label, kind_name(fit[i]->kind),
                                         i + 1 < end ? "," : "");
            list[total] = (dk_gallery_story){names[total], descs[total], c, page};
        }
    }
    *count = total;
    return list;
}

static void draw(const dk_gallery_story *story, const dk_canvas *page)
{
    sample all[SAMPLES_MAX];
    const sample *fit[SAMPLES_MAX];
    const context_id c = (context_id)story->context;
    unsigned n = collect(all), k = fitting(c, all, n, fit), cols, rows, i;
    int32_t tw, th;
    int32_t col_sizes[SAMPLES_MAX], row_sizes[SAMPLES_MAX];
    dk_sub_canvas col[SAMPLES_MAX], row[SAMPLES_MAX];
    grid(c, page->width, page->height, &cols, &rows);
    tile_size(c, (int32_t)page->width, &tw, &th);
    for (i = 0; i < cols; i++)
        col_sizes[i] = tw;
    for (i = 0; i < rows; i++)
        row_sizes[i] = th;
    dk_layout_rows_sized(page, rows, TILE_GAP, row_sizes, row);
    for (i = story->page * cols * rows; i < k && i < (story->page + 1) * cols * rows; i++) {
        unsigned at = i - story->page * cols * rows;
        dk_sub_canvas tile, slot;
        dk_layout_cols_sized(&row[at / cols].canvas, cols, TILE_GAP, col_sizes, col);
        tile = col[at % cols];
        chrome(c, &tile.canvas);
        slot = slot_box(c, &tile.canvas, clears_slot(c));
        widget(fit[i], &slot.canvas);
    }
}

void dk_gallery_run(const dk_gallery_story *story, const dk_canvas *page, dk_clip_count *cut)
{
    dk_sub_canvas root =
        dk_canvas_sub_counted(page, 0, 0, (int32_t)page->width, (int32_t)page->height, cut);
#ifdef DK_TEXT_CUT_COUNTED
    dk_story_count_cuts(cut);
#endif
    draw(story, &root.canvas);
#ifdef DK_TEXT_CUT_COUNTED
    dk_story_count_cuts(0);
#endif
}
