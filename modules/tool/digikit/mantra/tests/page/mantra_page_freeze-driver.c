/* Host test of the device page: Freeze (FUNC with ON turned left). */
#undef NDEBUG
#include "fakes/fake-page.h"

static uint32_t probe_on_at_freeze;
static uint32_t probe_owned_at_freeze;
static void probe_the_settings(void)
{
    probe_on_at_freeze = stored(2).on;
    probe_owned_at_freeze = owned;
}

/* FUNC with ON turned left: off first, then mute while the track is still active.
 * The next tick releases the track. */
static void func_with_on_turned_left_switches_off_then_freezes(void)
{
    begin();
    selected_track = 2;
    nudge(0, 1);
    assert(stored(2).on && owned == 4u && freeze_calls == 0);
    probe_on_at_freeze = 1;
    freeze_probe = probe_the_settings;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && freeze_track == 2u && "the Freeze of the selected track");
    assert(probe_on_at_freeze == 0 && probe_owned_at_freeze == 4u &&
           "off was written before the call, and the track was still active during it");
    assert(!stored(2).on && owned == 0 && "then released");
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "already off: nothing to freeze, no second call");
}

static void a_refused_mute_leaves_the_track_off(void)
{
    begin();
    nudge(0, 1);
    freeze_result = DK_E_BUSY;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "asked");
    assert(!stored(0).on && owned == 0 && "refused: off, as ON turned left without FUNC");
    freeze_result = 0;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "the track is off now: the same turn does nothing");
}

static void a_failed_store_mutes_nothing(void)
{
    begin();
    nudge(0, 1);
    fake_settings_put_result = DK_E_BUSY;
    click_func(0, -1, 1);
    assert(freeze_calls == 0 && "the store failed: no Freeze call");
    fake_settings_put_result = 0;
    assert(stored(0).on && owned == 1u && "and mantra stays on");
}

static void without_func_or_on_another_cell_there_is_no_freeze(void)
{
    begin();
    nudge(0, 1);
    nudge(0, -1);
    assert(!stored(0).on && freeze_calls == 0 && "ON left without FUNC only switches off");
    nudge(0, 1);
    click_func(2, 1, 1);
    click_func(1, 1, 1);
    click_func(0, 1, 1);
    assert(freeze_calls == 0 && stored(0).on && "FUNC with another cell or direction");
}

static void a_track_mantra_does_not_control_is_not_frozen(void)
{
    begin();
    owner_other = 1;
    nudge(0, 1);
    assert(stored(0).on && !owned && "on, but another module has the track");
    click_func(0, -1, 1);
    assert(freeze_calls == 0 && !stored(0).on && "a plain off: no call");
}

/* The same write on a track that is on. */
static void rival_writes_density_ten_staying_on(void)
{
    const int32_t ten[1] = {10};
    track_set_result r;
    assert(track_settings_set(0, 1, &dk_generators[0], ten, 1, track_settings_track_revision(0),
                              &r) == DK_OK);
}

static void a_freeze_from_older_settings_writes_and_mutes_nothing(void)
{
    begin();
    set_on(0, 1, "duo");
    mantra_sync();
    assert(stored(0).on && owned == 1u);
    wake(0, -1);
    fake_settings_after_get = rival_writes_density_ten_staying_on;
    const uint32_t puts_before = fake_settings.puts;
    turn_func(0, -6, 0);
    assert(freeze_calls == 0 && "a stale revision: no Freeze call");
    assert(stored(0).on && owned == 1u && fake_settings.puts == puts_before + 1u &&
           "only the other writer wrote, and mantra stays on");
}

int main(void)
{
    func_with_on_turned_left_switches_off_then_freezes();
    a_refused_mute_leaves_the_track_off();
    a_failed_store_mutes_nothing();
    without_func_or_on_another_cell_there_is_no_freeze();
    a_track_mantra_does_not_control_is_not_frozen();
    a_freeze_from_older_settings_writes_and_mutes_nothing();
    return 0;
}
