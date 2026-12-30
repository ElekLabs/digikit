/* Host test of page_title. */
#undef NDEBUG
#include "fakes/fake-track-input.h"

#include "page/page_title.h"

static void the_title(void)
{
    char title[PAGE_TITLE_MAX];
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 16);
    page_title_make(title, &in);
    assert(same(title, "T3 GRAVITY") && track_input_state(&in) == PAGE_EDIT);
    in.taken = 1;
    page_title_make(title, &in);
    assert(same(title, "T3 GRAVITY TAKEN"));
    s.on = 0;
    assert(track_input_state(&in) == PAGE_EDIT && "a track that is off is not taken");
    in.track = 15;
    in.taken = 0;
    page_title_make(title, &in);
    assert(same(title, "T16 GRAVITY"));
    s.generator = 0;
    page_title_make(title, &in);
    assert(same(title, "T16 NO GENERATOR"));
    in.track = -1;
    page_title_make(title, &in);
    assert(same(title, "NO TRACK"));
}

int main(void)
{
    build_table();
    the_title();
    return 0;
}
