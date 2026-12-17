/* The detach callback of a pushed firmware view, registered the one way: View slot 16 takes a std::function that the sweep runs with the view and the manager as arguments (finding 188,
   section 2.3). Our callback is a plain function of one word (a serial or a handle), kept in the function's storage next to the word, so a dialog, a window or any other view that needs to know
   when the firmware removed it registers through this call. Header only: the vtable word is 32 bits on the device (the host tests of the callers supply their own registration). */
#ifndef DK_UI_VIEW_DETACH_H
#define DK_UI_VIEW_DETACH_H
#include <stdint.h>
#include "fw_view.h"
#include "std_fn.h"

typedef void (*ui_view_gone_fn)(uint32_t word);

/* the sweep ran the detach callbacks: our two storage words are the word and the function */
static void ui_view_inv_gone(const uint32_t *any)
{
    ((ui_view_gone_fn)any[1])(any[0]);
}

/* `gone(word)` runs when the sweep removes `view`. */
static inline void ui_view_on_detach(uint8_t *view, uint32_t word, ui_view_gone_fn gone)
{
    fn f = ui_make_fn(word, (uint32_t)gone, ui_view_inv_gone);
    ((void (*)(uint8_t *, fn *))vtable(view)[VT_DETACH_ADD])(view, &f);
}

#endif
