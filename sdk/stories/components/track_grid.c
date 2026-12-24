/* Stories of the track grid component (<dk/ui/components/track_grid.h>): the stock screens it models (finding 211) are drawn on the whole screen. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* 16 cells from a mask of the cells that are on; `gone` marks the unavailable ones */
static void cells_of(dk_track_cell out[16], unsigned on, unsigned gone)
{
    for (unsigned k = 0; k < 16; k++) {
        out[k].label = 0;
        out[k].mark = 0;
        out[k].state = (gone >> k) & 1 ? DK_TRACK_CELL_UNAVAILABLE
                       : (on >> k) & 1 ? DK_TRACK_CELL_ON
                                       : DK_TRACK_CELL_OFF;
    }
}

/* CONTROL ALL CONFIG as the stock draws it: track 1 a MIDI track (unavailable), tracks 3, 5 and 12 off, the rest on */
static void track_grid_showcase(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {"CONTROL ALL CONFIG", "SELECT AFFECTED TRACKS:", cells, 16, 0, 0, 0, 0};
    cells_of(cells, 0xffffu & ~(1u << 2) & ~(1u << 4) & ~(1u << 11), 1u << 0);
    dk_track_grid_draw(c, &screen, 0);
}
/* COMPRESSOR ROUTING page 1: two pages, the dots show the first */
static void track_grid_routing_tracks(const dk_canvas *c)
{
    dk_track_cell cells[16];
    static const dk_paging paging = {0, 2};
    dk_track_grid screen = {"COMPRESSOR ROUTING", "SELECT TRACKS:", cells, 16, 0, 0, &paging, 0};
    cells_of(cells, (1u << 1) | (1u << 5) | (1u << 8) | (1u << 9) | (1u << 10), 0);
    dk_track_grid_draw(c, &screen, 0);
}
/* COMPRESSOR ROUTING page 2: L, R and FX under the labels IN (with its bracket) and SEND, then empty places; the dots show the second page */
static void track_grid_routing_send(const dk_canvas *c)
{
    static const dk_track_cell cells[3] = {
        {"L", DK_TRACK_CELL_ON, 0}, {"R", DK_TRACK_CELL_ON, 0}, {"FX", DK_TRACK_CELL_OFF, 0}};
    static const dk_track_span spans[2] = {{0, 1, "IN", 1}, {2, 2, "SEND", 0}};
    static const dk_paging paging = {1, 2};
    dk_track_grid screen = {"COMPRESSOR ROUTING", 0, cells, 3, spans, 2, &paging, 0};
    dk_track_grid_draw(c, &screen, 0);
}
/* every cell on, and every cell off: the whole grid lit and the whole grid outlined */
static void track_grid_all_on(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {"CONTROL ALL CONFIG", "SELECT AFFECTED TRACKS:", cells, 16, 0, 0, 0, 0};
    cells_of(cells, 0xffffu, 0);
    dk_track_grid_draw(c, &screen, 0);
}
static void track_grid_all_off(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {"CONTROL ALL CONFIG", "SELECT AFFECTED TRACKS:", cells, 16, 0, 0, 0, 0};
    cells_of(cells, 0, 0);
    dk_track_grid_draw(c, &screen, 0);
}
/* unavailable cells: every other track is a MIDI track; one page, so no dots */
static void track_grid_unavailable(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {"SELECT TRACKS", "AUDIO TRACKS ONLY:", cells, 16, 0, 0, 0, 0};
    cells_of(cells, 0x00ffu, 0xaaaau);
    dk_track_grid_draw(c, &screen, 0);
}
/* fewer cells than the grid holds, no title and no subtitle: the rest of the grid is empty places; a span past the first row and a reversed span are not drawn */
static void track_grid_sparse(const dk_canvas *c)
{
    static const dk_track_cell cells[2] = {{"A", DK_TRACK_CELL_ON, 0}, {"B", DK_TRACK_CELL_OFF, 0}};
    static const dk_track_span spans[3] = {
        {0, 1, "AB", 1}, {9, 10, "NOT SHOWN", 1}, {3, 2, "NOT", 1}};
    dk_track_grid screen = {0, 0, cells, 2, spans, 3, 0, 0};
    dk_track_grid_draw(c, &screen, 0);
}
/* a title wider than the bar is shortened by the title bar */
static void track_grid_long_title(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {
        "A TITLE FAR LONGER THAN THE SCREEN ALLOWS", "TRACKS:", cells, 16, 0, 0, 0, 0};
    cells_of(cells, 0x0f0fu, 0);
    dk_track_grid_draw(c, &screen, 0);
}
/* 12 tracks, three of them marked: the footer names the 12 keys */
static void track_grid_twelve(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid screen = {"TWELVE TRACKS", "05  SUB BASS", cells, 12, 0, 0, 0, 12};
    cells_of(cells, 1u << 4, 0);
    cells[0].mark = cells[4].mark = cells[11].mark = 1;
    dk_track_grid_draw(c, &screen, 0);
}
/* the style: a grid of 4 columns (the second row of cells moves up under the first) */
static void track_grid_style(const dk_canvas *c)
{
    dk_track_cell cells[16];
    dk_track_grid_style style = dk_track_grid_style_stock();
    dk_track_grid screen = {"FOUR COLUMNS", "TRACKS 1-8:", cells, 8, 0, 0, 0, 0};
    style.grid.cols = 4;
    cells_of(cells, 0x55u, 0);
    dk_track_grid_draw(c, &screen, &style);
}

static const dk_story track_grid_stories[] = {
    {"track-grid-showcase", track_grid_showcase, 0,
     "CONTROL ALL CONFIG as the stock draws it: track 1 a MIDI track, tracks 3, 5 and 12 off",
     DK_STORY_SCREEN},
    {"track-grid-routing-tracks", track_grid_routing_tracks, 0,
     "COMPRESSOR ROUTING, page 1 of 2: five tracks outlined, the rest lit", DK_STORY_SCREEN},
    {"track-grid-routing-send", track_grid_routing_send, 0,
     "COMPRESSOR ROUTING, page 2 of 2: L and R under IN with a bracket, FX under SEND, empty places",
     DK_STORY_SCREEN},
    {"track-grid-all-on", track_grid_all_on, 0, "every cell on", DK_STORY_SCREEN},
    {"track-grid-all-off", track_grid_all_off, 0, "every cell off", DK_STORY_SCREEN},
    {"track-grid-unavailable", track_grid_unavailable, 0,
     "every other track unavailable, on one page: no dots", DK_STORY_SCREEN},
    {"track-grid-sparse", track_grid_sparse, 0,
     "two cells, no title or subtitle: the rest is empty places; a span past the first row and a reversed span are left out",
     DK_STORY_SCREEN},
    {"track-grid-long-title", track_grid_long_title, 0, "a title wider than the bar is shortened",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"track-grid-twelve", track_grid_twelve, 0,
     "12 tracks with marked cells: the rest is empty places and the footer ends at TRG 1-12",
     DK_STORY_SCREEN},
    {"track-grid-style", track_grid_style, 0,
     "a style: 4 columns, so the second row of cells sits under the first four", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_track_grid(unsigned *count)
{
    *count = (unsigned)(sizeof track_grid_stories / sizeof track_grid_stories[0]);
    return track_grid_stories;
}
