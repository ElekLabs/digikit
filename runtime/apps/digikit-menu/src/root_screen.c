/* The DIGIKIT root's screen (root_screen.h). */
#include "root_screen.h"

enum { ROOT_LOGO_GAP = 5 }; /* rows between the rule under the title and the logo */

uint32_t root_screen_draw(const dk_canvas *c, const root_screen *s)
{
    const dk_selection_row_style settings = dk_selection_row_style_stock();
    dk_settings_pane_style style = dk_settings_pane_style_stock();
    dk_sub_canvas pane = dk_canvas_sub(c, 0, 0, DK_SETTINGS_PANE_W, (int32_t)c->height),
                  bar = dk_layout_inset(
                      c, DK_SETTINGS_PANE_W, 0,
                      (int32_t)c->width - DK_SETTINGS_PANE_W - DK_LIST_SETTINGS_BAR_W, 0),
                  row[8];
    /* as the stock settings list (finding 203 section 4): a last row needs its bar in the box, not the whole pitch, so five rows fit 64 */
    uint32_t fit =
                 bar.canvas.height >= (uint32_t)settings.height
                     ? (bar.canvas.height - (uint32_t)settings.height) / (uint32_t)settings.pitch +
                           1
                     : 0,
             shown, first;
    if (fit > 8)
        fit = 8;
    shown = s->count < fit ? s->count : fit;
    first = s->cursor >= shown ? s->cursor - shown + 1 : 0; /* the window follows the cursor */
    if (s->logo) {
        /* a fixed gap under the title's rule, whatever the number of rows (Em 2026-12-25) */
        const int32_t top = DK_SETTINGS_PANE_RULE_Y + 1 + ROOT_LOGO_GAP;
        style.icon = s->logo;
        style.icon_x = (DK_SETTINGS_PANE_W - s->logo->w) / 2;
        style.icon_bottom = (int32_t)c->height - top - s->logo->h;
    }
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_layout_list_rows(&bar.canvas, settings.pitch, shown, row);
    for (uint32_t i = 0; i < shown; i++) {
        char text[ROOT_SCREEN_TEXT];
        s->row(s->ctx, first + i, text);
        dk_selection_row_draw(&row[i].canvas, 0, text, first + i == s->cursor, &settings);
    }
    /* the hint strip's dotted line, in the gap above the first module row: it moves no row and scrolls with them */
    if (s->line > first && s->line - first < shown) {
        dk_hint_strip_style line = dk_hint_strip_style_stock();
        const dk_sub_canvas gap =
            dk_canvas_sub(c, DK_SETTINGS_PANE_W, (int32_t)(s->line - first) * settings.pitch - 2,
                          DK_LIST_SETTINGS_BAR_W, 1);
        line.height = 1;
        dk_hint_strip_draw(&gap.canvas, 0, &line);
    }
    /* the settings list's scroll bar, when the rows do not all fit (finding 203 section 5): the strip at the right edge; the component draws nothing for a list that fits */
    const dk_scrollbar_style strip = dk_scrollbar_style_stock();
    const dk_sub_canvas edge =
        dk_canvas_sub(c, (int32_t)c->width - strip.width, 0, strip.width, (int32_t)c->height);
    dk_scrollbar_draw(&edge.canvas, first, shown, s->count, &strip);
    dk_settings_pane_draw(&pane.canvas, "DIGIKIT", &style);
    return fit;
}
