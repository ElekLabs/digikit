/* browser_view.h. */
#include "browser_view.h"
#include "style_load.h"
#include <stddef.h>

/* Row `i` of `view` into `out`, whichever source the module gave: the row function, or the array at its stride (the module's header sizeof). A field the module's struct lacks stays zero. */
void dk_browser_list_item(const dk_browser_view *view, uint32_t i, dk_browser_item *out)
{
    *out = dk_browser_item_make(0, 0, 0, 0, 0);
    if (view->item) {
        view->item(view->arg, i, out);
        return;
    }
    {
        const uint8_t *from = (const uint8_t *)view->items + (size_t)i * view->item_size;
        uint8_t *to = (uint8_t *)out;
        uint32_t n = view->item_size < sizeof *out ? view->item_size : (uint32_t)sizeof *out;
        for (uint32_t k = 0; k < n; k++)
            to[k] = from[k];
    }
}

/* The view and the style of a call, resolved once: the first `size` bytes the caller gave over a stock one. 0 after the loud refusal. */
int dk_browser_list_resolve(const dk_browser_view *view, dk_browser_view *v,
                            const dk_browser_list_style *style, dk_browser_list_style *s)
{
    *v = dk_browser_view_make(0, 0);
    *s = dk_browser_list_style_stock();
    if (!dk_ui_style_load(v, sizeof *v, view, DK_BROWSER_VIEW_SIZE_V1, "browser_view"))
        return 0;
    if (!v->item && v->item_size < DK_BROWSER_ITEM_SIZE_V1) {
        dk_ui_style_refuse("browser_item", v->item_size);
        return 0;
    }
    return !style || dk_ui_style_load(s, sizeof *s, style, DK_BROWSER_LIST_STYLE_SIZE_V1,
                                      "browser_list_style");
}
