#include "../src/main/peer_link.h"
#include <dk/core/status.h>
#include <dk/shared/log_kinds.h>
#include <dk/machines/gen/machine.h> /* DK_OK */
#include <assert.h>
#include <string.h>

/* Host test of PeerLink (src/main/peer_link.c) over a fake window and clock. The reconcile of the owners is a script: `reconcile_status` is what a step answers. */

static PeerAudioWire wire;
volatile PeerAudioWire *const peer_audio_mailbox = &wire;

static uint32_t blocks;
uint32_t dkrt_blocks(void)
{
    return blocks;
}

static unsigned begins, steps;
static int32_t reconcile_status;
void peer_reconcile_begin(void)
{
    ++begins;
}
int32_t peer_reconcile_step(void)
{
    ++steps;
    return reconcile_status;
}

/* One UI pass at which the peer has run `frames` frames. */
static void pass(uint32_t frames)
{
    wire.heartbeat += frames;
    blocks += 10;
    peer_link_poll();
}

/* The peer boots: the receiver's first frame writes the epoch, then the version. */
static void boot(uint32_t epoch)
{
    memset(&wire, 0, sizeof(wire));
    wire.epoch = epoch;
    wire.version = PEER_AUDIO_V10;
}

static void run_to(PeerLinkState state)
{
    for (unsigned i = 0; i < 8 && peer_link_state() != state; ++i)
        pass(1);
    assert(peer_link_state() == state);
}

/* The state starts OFFLINE once; the tests go on from where the earlier one left it, so each begins by taking the link to the state it needs. */
static void test_a_word_that_is_not_ours_is_not_a_peer(void)
{
    assert(peer_link_state() == PEER_LINK_OFFLINE && peer_link_epoch() == 0);
    const uint32_t fills[] = {0, 0xBEEFBEEFu, 0xAAAAAAAAu, 0x55555555u, 0x44504000u, 0x45504109u};
    for (unsigned i = 0; i < sizeof(fills) / sizeof(fills[0]); ++i) {
        memset(&wire, 0, sizeof(wire));
        wire.version = fills[i];
        wire.epoch = 5;
        pass(1);
        pass(1);
        assert(peer_link_state() == PEER_LINK_OFFLINE);
        assert(peer_link_admit() == DK_E_BUSY && peer_link_acquire() == DK_E_BUSY);
    }
    /* the version without an epoch is not a started receiver either */
    boot(0);
    pass(1);
    assert(peer_link_state() == PEER_LINK_OFFLINE);
}

static void test_another_wire_version_is_incompatible(void)
{
    const uint32_t others[] = {PEER_AUDIO_V10 - 1, PEER_AUDIO_V10 + 1, PEER_AUDIO_MAGIC};
    for (unsigned i = 0; i < sizeof(others) / sizeof(others[0]); ++i) {
        boot(3);
        wire.version = others[i];
        pass(1);
        assert(peer_link_state() == PEER_LINK_OFFLINE);
        assert(peer_link_admit() == DK_E_CONTRACT && peer_link_acquire() == DK_E_CONTRACT);
    }
}

static void test_booting_waits_for_the_counter_to_move(void)
{
    boot(3);
    pass(0); /* a word left over from an earlier boot of the peer: the counter does not move */
    assert(peer_link_state() == PEER_LINK_BOOTING && peer_link_epoch() == 3);
    assert(peer_link_admit() == DK_E_BUSY);
    pass(0);
    assert(peer_link_state() == PEER_LINK_BOOTING);
    boot(4); /* another boot while waiting: the new epoch is taken, still not running */
    pass(0);
    assert(peer_link_state() == PEER_LINK_BOOTING && peer_link_epoch() == 4);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RUNNING && peer_link_epoch() == 4);
    assert(peer_link_admit() == 0 && peer_link_acquire() == 0 && peer_link_running());
    assert(begins == 0); /* the first epoch has nothing to reconcile */
}

static void test_a_stalled_counter_is_lost_and_the_same_epoch_resumes_without_reconcile(void)
{
    pass(1);
    pass(0);
    assert(peer_link_state() == PEER_LINK_RUNNING); /* a stall shorter than the bound */
    blocks += PEER_LINK_STALL_BLOCKS;
    pass(0);
    assert(peer_link_state() == PEER_LINK_LOST);
    assert(!peer_link_running() && peer_link_admit() == DK_E_BUSY);
    pass(0);
    assert(peer_link_state() == PEER_LINK_LOST);
    pass(1); /* the first sign of life is only watched */
    pass(1);
    assert(peer_link_state() == PEER_LINK_RUNNING && peer_link_epoch() == 4);
    assert(begins == 0 && steps == 0);
}

static void test_a_new_epoch_is_reconciled_and_only_then_running(void)
{
    unsigned before = begins;
    wire.version = 0xBEEFBEEFu; /* the stock firmware restarts the peer */
    pass(0);
    assert(peer_link_state() == PEER_LINK_LOST);
    boot(5);
    pass(1); /* the new epoch is seen */
    assert(peer_link_state() == PEER_LINK_LOST);
    reconcile_status = 1; /* LOADING */
    pass(1);
    assert(peer_link_state() == PEER_LINK_RECOVERING && peer_link_epoch() == 5);
    assert(peer_link_ready_epoch() == 0); /* the samples service waits for the reconcile */
    assert(begins == before + 1);
    assert(peer_link_running() && peer_link_admit() == 0); /* the transport admits the reconcile */
    assert(peer_link_acquire() == DK_E_BUSY);              /* the clients wait */
    unsigned s = steps;
    pass(1);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RECOVERING && steps == s + 2 && begins == before + 1);
    reconcile_status = DK_OK;
    pass(1);
    assert(peer_link_state() == PEER_LINK_RUNNING && peer_link_acquire() == 0);
    assert(begins == before + 1);         /* reconcile ran once for the epoch */
    assert(peer_link_ready_epoch() == 5); /* what the SampleStore table reports */
}

static void test_a_refused_reconcile_starts_again_with_the_next_sign_of_life(void)
{
    unsigned before = begins;
    boot(6);
    pass(0);
    assert(peer_link_state() == PEER_LINK_LOST);
    reconcile_status = DK_E_FORMAT;
    pass(1); /* the new epoch is seen */
    pass(1);
    assert(peer_link_state() == PEER_LINK_RECOVERING && begins == before + 1);
    pass(1); /* the step is refused */
    assert(peer_link_state() == PEER_LINK_LOST);
    reconcile_status = DK_OK;
    pass(1);
    pass(1); /* the epoch (6) was never synced: not a plain resume */
    assert(peer_link_state() == PEER_LINK_RECOVERING && begins == before + 2);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RUNNING);
}

static void test_an_epoch_change_under_a_running_link_is_lost(void)
{
    unsigned before = begins;
    wire.epoch = 7; /* restarted between two passes, faster than the stall bound */
    pass(1);
    assert(peer_link_state() == PEER_LINK_LOST);
    pass(1);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RECOVERING && peer_link_epoch() == 7);
    assert(begins == before + 1);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RUNNING);
}

static void test_a_restart_during_the_reconcile_is_lost(void)
{
    reconcile_status = 1;
    boot(8);
    pass(0);
    pass(1);
    pass(1);
    assert(peer_link_state() == PEER_LINK_RECOVERING);
    wire.epoch = 9;
    pass(1);
    assert(peer_link_state() == PEER_LINK_LOST);
    reconcile_status = DK_OK;
    run_to(PEER_LINK_RUNNING);
    assert(peer_link_epoch() == 9);
}

static void test_mark_lost(void)
{
    peer_link_mark_lost();
    assert(peer_link_state() == PEER_LINK_LOST);
    peer_link_mark_lost();
    assert(peer_link_state() == PEER_LINK_LOST);
    run_to(PEER_LINK_RUNNING); /* the counter moves, the epoch is the synced one */
}

/* A request waits for the peer for a bounded time, then fails with an error the caller can show; the wait starts again when the peer has run. */
static void test_the_wait_for_the_peer_is_bounded(void)
{
    boot(10);
    wire.version = 0;
    pass(0); /* running -> lost */
    assert(peer_link_state() == PEER_LINK_LOST);
    assert(peer_link_acquire() == DK_E_BUSY); /* the wait starts */
    blocks += PEER_LINK_WAIT_BLOCKS;
    assert(peer_link_acquire() == DK_E_BUSY); /* up to the bound */
    blocks += 1;
    assert(peer_link_acquire() == DK_E_PEER_NOT_READY);
    assert(peer_link_acquire() == DK_E_PEER_NOT_READY); /* it stays failed while the peer is away */
    boot(10);
    run_to(PEER_LINK_RECOVERING);
    run_to(PEER_LINK_RUNNING);
    assert(peer_link_acquire() == 0);
    wire.version = 0;
    pass(0);
    assert(peer_link_acquire() == DK_E_BUSY); /* a new wait */
}

static void test_state_changes_are_events_only_for_a_listener(void)
{
    PeerLogEvent e;
    peer_link_listen(true);
    while (peer_link_event_next(&e)) {
    }
    boot(11);
    wire.version = PEER_AUDIO_V10;
    run_to(PEER_LINK_RUNNING);
    unsigned seen = 0;
    while (peer_link_event_next(&e)) {
        assert(e.kind == DK_LOG_PEER_EVENT && e.arg[1] == PEER_EVENT_LINK);
        ++seen;
        if (e.arg[2] == PEER_LINK_RUNNING) {
            assert(e.arg[0] == 11);
            assert(e.arg[4] == PEER_LINK_RESUMED || e.arg[4] == PEER_LINK_RECONCILED);
        }
    }
    assert(seen >= 2);
    peer_link_listen(false);
    wire.version = 0;
    pass(0);
    assert(!peer_link_event_next(&e));
}

int main(void)
{
    test_a_word_that_is_not_ours_is_not_a_peer();
    test_another_wire_version_is_incompatible();
    test_booting_waits_for_the_counter_to_move();
    test_a_stalled_counter_is_lost_and_the_same_epoch_resumes_without_reconcile();
    test_a_new_epoch_is_reconciled_and_only_then_running();
    test_a_refused_reconcile_starts_again_with_the_next_sign_of_life();
    test_an_epoch_change_under_a_running_link_is_lost();
    test_a_restart_during_the_reconcile_is_lost();
    test_mark_lost();
    test_the_wait_for_the_peer_is_bounded();
    test_state_changes_are_events_only_for_a_listener();
    return 0;
}
