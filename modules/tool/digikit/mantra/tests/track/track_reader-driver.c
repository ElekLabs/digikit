/* Host test of track_reader over a fake sequencer. */
#undef NDEBUG
#include "fakes/fake-jobs.h"
#include "fakes/fake-sequencer.h"

#include "track/track_reader.h"

static void begin(void)
{
    fake_sequencer_reset();
    track_reader_init((dk_sequencer *)1);
}

static void the_length_comes_from_the_sequencer(void)
{
    begin();
    track_steps = 24;
    assert(track_reader_length(0) == 24);
}

static void a_device_without_a_track_length_gets_sixteen_steps(void)
{
    begin();
    track_result = DK_E_NOT_FOUND;
    track_steps = 40; /* not read: the call failed */
    assert(track_reader_length(0) == 16);
}

static void a_length_unknown_now_is_0_and_not_logged(void)
{
    const int32_t not_now[] = {DK_E_BUSY, DK_E_RANGE};
    for (unsigned i = 0; i < sizeof not_now / sizeof not_now[0]; ++i) {
        begin();
        track_result = not_now[i];
        assert(track_reader_length(0) == 0 && logs == 0);
        track_result = 0;
        assert(track_reader_length(0) == 16 && "asked again");
    }
}

static void a_length_call_refused_for_good_is_0_and_logged_once(void)
{
    begin();
    track_result = DK_E_CONTRACT;
    for (uint32_t i = 0; i < 3; ++i)
        assert(track_reader_length(0) == 0);
    assert(logs == 1);
}

static void a_muted_trig_is_not_a_trig(void)
{
    begin();
    uint8_t trigs[GENERATOR_MASK_BYTES];
    trigs_state.trig[0] = 0xfc;
    trigs_state.muted[0] = 0x04;
    assert(track_reader_trigs(0, trigs) && trigs[0] == 0xf8);
    trigs_result = DK_E_BUSY;
    assert(!track_reader_trigs(0, trigs) && logs == 0);
}

static void the_position_says_playing_stopped_or_unknown(void)
{
    begin();
    position_step = 3;
    assert(track_reader_position(0) == 3 && !track_reader_is_stopped(0));
    position_result = DK_E_STATE;
    assert(track_reader_position(0) == -1 && track_reader_is_stopped(0));
    position_result = DK_E_BUSY;
    assert(track_reader_position(0) == -1 && !track_reader_is_stopped(0) && "not a stop");
}

static void no_pattern_page_is_the_sequencers_status_not_page_0(void)
{
    begin();
    page_result = 3;
    assert(track_reader_pattern_page() == 3);
    page_result = DK_E_BUSY;
    assert(track_reader_pattern_page() == DK_E_BUSY);
}

int main(void)
{
    the_length_comes_from_the_sequencer();
    a_device_without_a_track_length_gets_sixteen_steps();
    a_length_unknown_now_is_0_and_not_logged();
    a_length_call_refused_for_good_is_0_and_logged_once();
    a_muted_trig_is_not_a_trig();
    the_position_says_playing_stopped_or_unknown();
    no_pattern_page_is_the_sequencers_status_not_page_0();
    return 0;
}
