/* The view of a browser list call (<dk/ui/components/browser_list.h>) as a draw reads it. One source (browser_view.c) for the package's list and for the lists of a focus that a module links. */
#ifndef DK_SDK_UI_BROWSER_VIEW_H
#define DK_SDK_UI_BROWSER_VIEW_H
#include <dk/ui/components/browser_list.h>

/** Row `i` of a resolved view into `out`, whichever source it has (the row function, or the array at its stride); `out` is zeroed first. */
void dk_browser_list_item(const dk_browser_view *view, uint32_t i, dk_browser_item *out);

/** The view and the style of a browser list call, resolved once (`view` and `style` over the stock ones, as `dk_ui_style_load` does). `style` NULL is the stock style.
 *  @return 1 when `v` and `s` hold what to draw with; 0 after the loud refusal (draw nothing). */
int dk_browser_list_resolve(const dk_browser_view *view, dk_browser_view *v,
                            const dk_browser_list_style *style, dk_browser_list_style *s);
#endif
