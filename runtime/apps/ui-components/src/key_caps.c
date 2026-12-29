/* core/ui-components: the key caps (<dk/ui/components/key_caps.h>). Compiled into whoever uses them (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/key_caps.h>

/* A small cap: an outline without corners and with a lower edge of two rows. */
static int32_t small_cap(const dk_canvas *c, int32_t x, const char *name)
{
    const int32_t w = c->text_width(c, name) + 2 * DK_KEY_CAPS_SMALL_PAD;
    const int32_t bottom = DK_KEY_CAPS_SMALL_H - 1;
    c->fill_rect(c, x + 1, 0, x + w - 2, 0, 1);
    c->fill_rect(c, x, 1, x, bottom - 1, 1);
    c->fill_rect(c, x + w - 1, 1, x + w - 1, bottom - 1, 1);
    c->fill_rect(c, x + 1, bottom - 1, x + w - 2, bottom, 1);
    c->text(c, x + DK_KEY_CAPS_SMALL_PAD, DK_KEY_CAPS_SMALL_TEXT_Y, name);
    return w;
}

static int32_t large_width(const dk_canvas *c, const char *name)
{
    return c->text_width_in(c, DK_FONT_LARGE, name) + 2 * DK_KEY_CAPS_LARGE_PAD;
}

/* The names of the two caps; the first is NULL when no key is held. 0 when there is nothing to show. */
static int names_of(const dk_key_combo *keys, uint32_t device, const char *name[2],
                    char press[DK_KEY_NAMES_PRESS_BYTES])
{
    if (!keys || !keys->press_count)
        return 0;
    dk_key_names_press(press, device, keys->press, keys->press_count);
    name[0] = keys->hold ? dk_key_name(device, keys->hold) : 0;
    name[1] = press;
    return 1;
}

int32_t dk_key_caps_width(const dk_canvas *c, const dk_key_combo *keys, uint32_t device,
                          dk_key_caps_size size)
{
    const char *name[2];
    char press[DK_KEY_NAMES_PRESS_BYTES];
    const int large = size == DK_KEY_CAPS_LARGE;
    int32_t width = 0;
    if (!c || (large ? !c->text_width_in : !c->text_width) || !names_of(keys, device, name, press))
        return 0;
    for (int i = 0; i < 2; i++)
        if (name[i])
            width += large ? large_width(c, name[i])
                           : c->text_width(c, name[i]) + 2 * DK_KEY_CAPS_SMALL_PAD;
    if (name[0])
        width += large ? DK_KEY_CAPS_LARGE_JOIN : DK_KEY_CAPS_SMALL_JOIN;
    return width;
}

int32_t dk_key_caps_draw(const dk_canvas *c, const dk_key_combo *keys, uint32_t device,
                         dk_key_caps_size size)
{
    const char *name[2];
    char press[DK_KEY_NAMES_PRESS_BYTES];
    const int large = size == DK_KEY_CAPS_LARGE;
    const int32_t width = dk_key_caps_width(c, keys, device, size);
    int32_t x = 0;
    if (!width || !c->fill_rect || !c->text || (large && (!c->frame_rect || !c->text_in)) ||
        !names_of(keys, device, name, press))
        return 0;
    for (int i = 0; i < 2; i++) {
        if (!name[i])
            continue;
        if (large) {
            const int32_t w = large_width(c, name[i]);
            c->frame_rect(c, x, DK_KEY_CAPS_LARGE_Y, x + w - 1,
                          DK_KEY_CAPS_LARGE_Y + DK_KEY_CAPS_LARGE_CAP_H - 1, 1);
            /* the large font stands three rows above its cap, at the top of the box */
            c->text_in(c, x + DK_KEY_CAPS_LARGE_PAD, 0, DK_FONT_LARGE, name[i]);
            x += w;
            if (!i) {
                c->text(c, x + DK_KEY_CAPS_LARGE_PLUS_X,
                        DK_KEY_CAPS_LARGE_Y + DK_KEY_CAPS_LARGE_PLUS_Y, "+");
                x += DK_KEY_CAPS_LARGE_JOIN;
            }
        } else {
            x += small_cap(c, x, name[i]);
            if (!i) {
                c->text(c, x + DK_KEY_CAPS_SMALL_PLUS_GAP, DK_KEY_CAPS_SMALL_TEXT_Y, "+");
                x += DK_KEY_CAPS_SMALL_JOIN;
            }
        }
    }
    return width;
}
