/* The one check of a struct that crosses from a module into shared drawing code (docs/design/design-system.md, "Where component code lives"). Such a struct starts with its `size` in
   bytes, written by its `_stock()` or `_init()` constructor. The code reads the first `size` bytes and takes every field beyond them from the stock value, so a module built
   against an older, smaller struct keeps working. A `size` below the first version's size (the struct was not made by its constructor) is refused loudly and the call draws
   nothing: on the device it logs a warning with the struct's name and `size`, in a hosted build (the host stories and tests) it aborts.

   Shared by the system package (runtime/apps/ui-components) and by the SDK's own sources. */
#ifndef DK_SDK_UI_STYLE_LOAD_H
#define DK_SDK_UI_STYLE_LOAD_H
#include <stdint.h>
#if __STDC_HOSTED__
#include <stdlib.h>
#elif !defined(DK_UI_STYLE_REFUSED)
#include <dk/core/log.h>
/* the log of a module's copy; the system package names its own (ui_components.h) */
#define DK_UI_STYLE_REFUSED(name, size) dk_log(DK_LOG_WARN, name, size)
#endif

/** The loud refusal of a struct (or a stride) that is below its first version. */
static inline void dk_ui_style_refuse(const char *name, uint32_t size)
{
#if __STDC_HOSTED__
    (void)name;
    (void)size;
    abort();
#else
    DK_UI_STYLE_REFUSED(name, size);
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

#endif
