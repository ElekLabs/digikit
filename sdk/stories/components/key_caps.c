/* Stories of the key caps component (<dk/ui/components/key_caps.h>). */
#include <dk/ui/components/key_caps.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static void caps_at(const dk_canvas *c, dk_key_chord chord, uint32_t device, dk_key_caps_size size)
{
    const int32_t h = size == DK_KEY_CAPS_LARGE ? DK_KEY_CAPS_LARGE_H : DK_KEY_CAPS_SMALL_H;
    dk_sub_canvas box = dk_layout_place(c, dk_key_caps_width(c, &chord, device, size), h,
                                        DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_key_caps_draw(&box.canvas, &chord, device, size);
}

/* small caps of two keys, in the centre */
static void key_caps_showcase(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(DK_KEY_FUNC, DK_KEY_UP, 1), dk_story_device(), DK_KEY_CAPS_SMALL);
}
/* large caps of two keys */
static void key_caps_large(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(DK_KEY_FUNC, DK_KEY_YES, 1), dk_story_device(), DK_KEY_CAPS_LARGE);
}
/* a range of keys in one cap */
static void key_caps_range(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(DK_KEY_TRK, DK_KEY_TRIG1, 16), dk_story_device(),
            DK_KEY_CAPS_SMALL);
}
/* one key without a held key */
static void key_caps_one(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(0, DK_KEY_YES, 1), dk_story_device(), DK_KEY_CAPS_SMALL);
}
/* the name that the panel of the device prints */
static void key_caps_printed(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(DK_KEY_TRK, DK_KEY_SRC, 1), dk_story_device(), DK_KEY_CAPS_SMALL);
}
/* no keys: nothing */
static void key_caps_none(const dk_canvas *c)
{
    caps_at(c, dk_key_chord_make(0, 0, 0), dk_story_device(), DK_KEY_CAPS_SMALL);
}

static const dk_story key_caps_stories[] = {
    {"key-caps-showcase", key_caps_showcase, 0, "the small caps of FUNC and UP", DK_STORY_PAGE},
    {"key-caps-large", key_caps_large, 0, "the large caps of FUNC and YES", DK_STORY_PAGE},
    {"key-caps-range", key_caps_range, 0, "a range of keys is one cap", DK_STORY_PAGE},
    {"key-caps-one", key_caps_one, 0, "one key, with no key to hold", DK_STORY_PAGE},
    {"key-caps-printed", key_caps_printed, 0, "the SRC key as the panel of the device prints it",
     DK_STORY_PAGE},
    {"key-caps-none", key_caps_none, 0, "no keys draws nothing", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_key_caps(unsigned *count)
{
    *count = (unsigned)(sizeof key_caps_stories / sizeof key_caps_stories[0]);
    return key_caps_stories;
}
