/* page_title: see page_title.h. */
#include "page_title.h"

#include <dk/core/text.h>

page_state page_title_state(const track_input *in)
{
    if (in->track < 0 || !in->setting)
        return PAGE_NO_TRACK;
    if (!in->setting->generator)
        return PAGE_GONE;
    return in->taken && in->setting->on ? PAGE_TAKEN : PAGE_EDIT;
}

static uint32_t append_upper(char *to, uint32_t at, uint32_t cap, const char *from)
{
    for (; *from && at + 1u < cap; ++from)
        to[at++] = *from >= 'a' && *from <= 'z' ? (char)(*from - 'a' + 'A') : *from;
    to[at] = 0;
    return at;
}

void page_title_make(char title[PAGE_TITLE_MAX], const track_input *in)
{
    const page_state state = page_title_state(in);
    char number[12];
    uint32_t at = 0;
    title[0] = 0;
    if (state == PAGE_NO_TRACK) {
        dk_text_copy(title, PAGE_TITLE_MAX, "NO TRACK");
        return;
    }
    dk_text_itoa(number, in->track + 1);
    at = dk_text_append(title, PAGE_TITLE_MAX, at, "T");
    at = dk_text_append(title, PAGE_TITLE_MAX, at, number);
    at = dk_text_append(title, PAGE_TITLE_MAX, at, " ");
    if (state == PAGE_GONE) {
        dk_text_append(title, PAGE_TITLE_MAX, at, "NO GENERATOR");
        return;
    }
    at = append_upper(title, at, PAGE_TITLE_MAX, in->setting->generator->label);
    if (state == PAGE_TAKEN) {
        at = dk_text_append(title, PAGE_TITLE_MAX, at, " ");
        dk_text_append(title, PAGE_TITLE_MAX, at, "TAKEN");
    }
}
