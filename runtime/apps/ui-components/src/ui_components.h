/* The one check of a style that crosses into the system package (docs/design/design-system.md section 16, "Where component code lives"). A style struct starts with its `size` in bytes, written
   by its `_stock()` constructor. The package reads the first `size` bytes and takes every field beyond them from the stock style, so a module built against an older, smaller struct keeps
   working. A `size` below the first version's size (the struct was not made by its constructor) is refused loudly and the call draws nothing: on the device the package logs it (a warning
   event with the struct's name and its `size` as value), in a hosted build (the host stories and tests) it aborts. The check runs once per draw call, not per cell. Private to this module's C files. */
#ifndef DK_UI_COMPONENTS_H
#define DK_UI_COMPONENTS_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/controls/focus.h>
#include <dk/ui/components/browser_list.h>
#if __STDC_HOSTED__
#include <stdlib.h>
#else
/* defined by the package (runtime/core/src/rs/src/package/ui_components.rs): appends a warning event with the first 16 characters of `what` and `value` to the runtime's log */
void dk_ui_style_refused(const char *what, uint32_t value);
#endif

/** The rows the box of a list holds, which the focus keeps for the page of a FUNC move: called by the list's draw on every frame (package-internal: it is not an import of a module). */
void dk_focus_list_shown(dk_focus *focus, dk_component list, uint32_t rows);

/** The window start of a list, the cursor and the window of a panel and the page of a scroll component: read and reported by the draws of the package (package-internal: not imports of a module). */
uint32_t dk_focus_list_top(dk_focus *focus, dk_component list);
uint32_t dk_focus_panel_top(dk_focus *focus, dk_component panel);
uint32_t dk_focus_panel_selected(dk_focus *focus, dk_component panel);
void dk_focus_panel_shown(dk_focus *focus, dk_component panel, uint32_t rows);
uint32_t dk_focus_scroll_top(dk_focus *focus, dk_component scroll);
void dk_focus_scroll_set(dk_focus *focus, dk_component scroll, uint32_t count, uint32_t fit);

/** Row `i` of a resolved view into `out`, whichever source it has (the row function, or the array at its stride); `out` is zeroed first (package-internal). */
void dk_browser_list_item(const dk_browser_view *view, uint32_t i, dk_browser_item *out);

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

/** The loud refusal of a struct (or a stride) that is below its first version: logged on the device (a warning event with `name` and `size`), an abort in a hosted build. */
static inline void dk_ui_style_refuse(const char *name, uint32_t size)
{
#if __STDC_HOSTED__
    (void)name;
    (void)size;
    abort();
#else
    dk_ui_style_refused(name, size);
#endif
}

/** Fills `out` (`full` bytes, already holding the stock style) from `style` (whose first member is its `uint32_t size`): the first `min(size, full)` bytes come from the caller, the rest stay stock.
 *  @return 1 when the style is usable; 0 after the loud refusal, when its `size` is below `min` (the first version's size). */
static inline int dk_ui_style_load(void *out, uint32_t full, const void *style, uint32_t min,
                                   const char *name)
{
    uint32_t size = *(const uint32_t *)style, n = size < full ? size : full;
    const uint8_t *s = (const uint8_t *)style;
    uint8_t *d = (uint8_t *)out;
    if (size >= min) {
        for (uint32_t i = 0; i < n; i++)
            d[i] = s[i];
        return 1;
    }
    dk_ui_style_refuse(name, size); /* a struct was not made by its constructor */
    return 0;
}

/** The style of a draw call, resolved once: `style` NULL is the stock style; else its first `size` bytes over the stock one.
 *  @return 1 when `out` holds the style to draw with; 0 after the loud refusal (draw nothing). */
static inline int dk_ui_row_style_resolve(dk_param_row_style *out, const dk_param_row_style *style)
{
    *out = dk_param_row_style_stock();
    return !style ||
           dk_ui_style_load(out, sizeof *out, style, DK_PARAM_ROW_STYLE_SIZE_V1, "param_row_style");
}

#endif
