/* The one check of a style that crosses into the system package (docs/design/design-system.md section 16, "Where component code lives"): `size` and `version` come first in the struct and
   are compared on every call. A style that fails is refused loudly and the call draws nothing: on the device the package logs it (a warning event with the struct's name and its `version << 16 | size` as value), in a hosted
   build (the host stories and tests) it aborts. Private to this module's C files. */
#ifndef DK_UI_COMPONENTS_H
#define DK_UI_COMPONENTS_H
#include <stdint.h>
#if __STDC_HOSTED__
#include <stdlib.h>
#else
/* defined by the package (runtime/core/src/rs/src/package/ui_components_link.rs): appends a warning event with the first 16 characters of `what` and `value` to the runtime's log */
void dk_ui_style_refused(const char *what, uint32_t value);
#endif

/** 1 when the style's `size` and `version` are the ones this code was built with; else 0 after the loud refusal. */
static inline int dk_ui_style_ok(const char *name, uint32_t size, uint32_t want_size,
                                 uint32_t version, uint32_t want_version)
{
    if (size == want_size && version == want_version)
        return 1;
#if __STDC_HOSTED__
    (void)name;
    abort(); /* a style struct was not made by its _stock() constructor */
#else
    dk_ui_style_refused(name, (uint32_t)version << 16 | size);
#endif
    return 0;
}

#endif
