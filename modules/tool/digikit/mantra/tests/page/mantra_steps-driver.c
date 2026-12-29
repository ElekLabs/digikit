/* Host test of mantra_steps: which steps the row shows, and the playhead. */
#undef NDEBUG
#include "fakes/fake-track-input.h"

static void the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length(void)
{
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 40);
    in.steps_page = 1;
    mantra_steps r = mantra_steps_make(&in);
    assert(r.first == 16 && r.count == 16 && r.playhead == PAGE_NO_PLAYHEAD);
    in.steps_page = 2;
    r = mantra_steps_make(&in);
    assert(r.first == 32 && r.count == 8 && "steps past the length are not drawn");
    in.steps_page = 3;
    assert(mantra_steps_make(&in).count == 0 && "a page past the end of a shortened track");
    in.steps_page = -1;
    assert(mantra_steps_make(&in).count == 0 && "no row when the page is not known");
}

static void the_playhead_is_marked_only_when_it_is_on_the_page(void)
{
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 48);
    in.steps_page = 1;
    const int32_t at[] = {20, 16, 31, 3, 32, PAGE_NO_PLAYHEAD};
    const int32_t box[] = {4, 0, 15, -1, -1, -1};
    for (uint32_t i = 0; i < sizeof at / sizeof at[0]; ++i) {
        in.position = at[i];
        assert(mantra_steps_make(&in).playhead == box[i]);
    }
}

int main(void)
{
    build_table();
    the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length();
    the_playhead_is_marked_only_when_it_is_on_the_page();
    return 0;
}
