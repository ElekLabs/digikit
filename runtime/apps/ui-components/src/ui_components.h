/* The declarations the sources of this module share. The one check of a style that crosses into the system package is sdk/src/ui/style_load.h; the package logs a refusal through
   `dk_ui_style_refused`. Private to this module's C files. */
#ifndef DK_UI_COMPONENTS_H
#define DK_UI_COMPONENTS_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/components/browser_list.h>
#if !__STDC_HOSTED__
/* defined by the package (runtime/core/src/rs/src/package/ui_components.rs): appends a warning event with the first 16 characters of `what` and `value` to the runtime's log */
void dk_ui_style_refused(const char *what, uint32_t value);
#define DK_UI_STYLE_REFUSED(name, size) dk_ui_style_refused(name, size)
#endif
#include "../../../../sdk/src/ui/style_load.h"

/** Row `i` of a resolved view into `out`, whichever source it has (the row function, or the array at its stride); `out` is zeroed first (package-internal). */
void dk_browser_list_item(const dk_browser_view *view, uint32_t i, dk_browser_item *out);

/** The rows of `text` wrapped for the box `c` (package-internal: the focus's page draw sets them in its scroll component). */
struct dk_page_lines;
uint32_t dk_scroll_page_rows(const dk_canvas *c, const struct dk_page_lines *lines);

/** The view and the style of a browser list call, resolved once (`view` and `style` over the stock ones, as `dk_ui_style_load` does). `style` NULL is the stock style.
 *  @return 1 when `v` and `s` hold what to draw with; 0 after the loud refusal (draw nothing). */
int dk_browser_list_resolve(const dk_browser_view *view, dk_browser_view *v,
                            const dk_browser_list_style *style, dk_browser_list_style *s);

/** The draw of `dk_browser_list_draw` over a view and a style that were resolved already (private: the focus's draw resolves once and sets the cursor). */
uint32_t dk_browser_list_draw_resolved(const dk_canvas *c, const dk_browser_view *v,
                                       const dk_browser_list_style *s);

/** Draws one cell with an already resolved style (private: the row and the page resolve once per call, the cell imports resolve their own). */
void dk_param_cell_draw_resolved(const dk_canvas *c, const dk_param_cell *cell,
                                 dk_param_picture_fn *picture, const void *picture_arg,
                                 const dk_glyph *knob, const dk_param_row_style *style);

/** The style of a draw call, resolved once: `style` NULL is the stock style; else its first `size` bytes over the stock one.
 *  @return 1 when `out` holds the style to draw with; 0 after the loud refusal (draw nothing). */
static inline int dk_ui_row_style_resolve(dk_param_row_style *out, const dk_param_row_style *style)
{
    *out = dk_param_row_style_stock();
    return !style ||
           dk_ui_style_load(out, sizeof *out, style, DK_PARAM_ROW_STYLE_SIZE_V1, "param_row_style");
}

#endif
