#include "../src/main/pump.h"
#include "../src/main/transport.h"
#include <dk/core/status.h>
#include <dk/gen/machine.h> /* DK_OK */
#include <assert.h>
#include <string.h>

/* Host test of the pump (src/main/pump.c) over the real transport (transport.c) and a fake mailbox. `peer_answers` stands for the peer's audio frame (response := request), and
 * `peer_audio_pump` for the block interrupt. */

/* Time passes with the interrupt: `n` blocks of the pump (nothing is queued in the tests that use it). */
static void advance(uint32_t n)
{
    for (uint32_t i = 0; i < n; ++i)
        peer_audio_pump();
}
static const uint32_t minute = 60 * 1500;

static PeerAudioWire wire;
volatile PeerAudioWire *const peer_audio_mailbox = &wire;

static void reset(void)
{
    (void)peer_audio_settle_idle();
    memset(&wire, 0, sizeof(wire));
    wire.version = PEER_AUDIO_V8;
    for (uint32_t type = 0; type <= PEER_AUDIO_VOICE_TYPES; ++type)
        pump_drop_type(type);
    wire.request = wire.response = 0;
    peer_audio_pump();
}

static void peer_answers(void)
{
    wire.response = wire.request;
}

static void queue(uint32_t bank, uint32_t offset, uint32_t frames, int16_t first)
{
    PumpChunk *slot = pump_begin();
    assert(slot);
    for (uint32_t i = 0; i < frames; ++i)
        slot->pcm[i] = (int16_t)(first + (int16_t)i);
    pump_commit(slot, bank, 7, offset, frames);
}

static const uint32_t bank = 1u << 16 | 3;

static void test_the_interrupt_posts_one_chunk_when_the_peer_has_answered(void)
{
    reset();
    queue(bank, 0, 224, 10);
    queue(bank, 224, 5, 300);
    peer_audio_pump();
    assert(wire.request == wire.response + 1 && wire.command == PEER_AUDIO_POOL_WRITE);
    assert(wire.bank == bank && wire.generation == 7 && wire.offset == 0 && wire.count == 224);
    assert(wire.pcm[0] == 10 && wire.pcm[223] == 233);
    uint32_t seq = wire.request;
    peer_audio_pump(); /* the peer has not taken it: the mailbox stays */
    assert(wire.request == seq && wire.offset == 0);
    peer_answers();
    peer_audio_pump();
    assert(wire.request == seq + 1 && wire.offset == 224 && wire.count == 5 && wire.pcm[4] == 304);
    peer_answers();
    peer_audio_pump();
    assert(wire.request == seq + 1); /* the ring is empty */
}

static void test_a_command_about_the_entry_waits_for_its_chunks_and_others_do_not(void)
{
    reset();
    uint32_t ticket;
    queue(bank, 0, 10, 0);
    PeerAudioRequest publish = {PEER_AUDIO_POOL_PUBLISH, bank, 7, 0, 0};
    assert(peer_audio_info.submit(&publish, 0, 0, &ticket) == DK_E_BUSY);
    PeerAudioRequest other = {PEER_AUDIO_POOL_RESERVE, 1u << 16 | 4, 44100, 0, 100};
    assert(peer_audio_info.submit(&other, 0, 0, &ticket) == DK_OK); /* another entry goes ahead */
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_RESERVE); /* the task's command holds the mailbox */
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE);
    peer_answers();
    assert(peer_audio_info.submit(&publish, 0, 0, &ticket) ==
           DK_OK); /* the chunks are on the wire */
    assert(wire.command == PEER_AUDIO_POOL_PUBLISH);
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
}

static void test_the_interrupt_leaves_the_mailbox_to_a_command_nobody_has_polled(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest free_query = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    peer_answers();
    wire.generation = 99; /* the answer */
    queue(bank, 0, 4, 0);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_FREE && wire.generation == 99); /* not yet polled */
    assert(peer_audio_info.poll(ticket) == DK_OK && peer_audio_reply_token() == 99);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE);
}

static void test_the_reply_words_of_a_command_are_safe_until_they_are_copied(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest stats = {PEER_AUDIO_STATS, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&stats, 0, 0, &ticket) == DK_OK);
    wire.pcm[0] = 1234;
    wire.pcm[1] = 0;
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
    queue(bank, 0, 4, 77);
    peer_audio_pump(); /* the interrupt between the poll and the copy */
    assert(wire.command == PEER_AUDIO_STATS && wire.pcm[0] == 1234);
    uint32_t words[1];
    assert(peer_audio_reply_words(words, 1));
    int16_t halves[2];
    memcpy(halves, words,
           sizeof(halves)); /* the words are the mailbox's halfwords, copied as they are */
    assert(halves[0] == 1234 && halves[1] == 0);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE && wire.pcm[0] == 77);
}

static void test_cancelled_chunks_are_skipped_and_a_full_ring_refuses(void)
{
    reset();
    for (uint32_t i = 0; i < PUMP_SLOTS; ++i)
        queue(i % 2 ? bank : (1u << 16 | 5), i, 1, 0);
    assert(pump_begin() == 0);
    assert(pump_holds(bank) && pump_holds(1u << 16 | 5));
    pump_cancel(1u << 16 | 5);
    assert(!pump_holds(1u << 16 | 5));
    peer_audio_pump();
    assert(wire.bank == bank && wire.offset == 1); /* slot 0 was cancelled */
    assert(pump_begin() != 0);                     /* slots are free again */
}

static void test_a_peer_that_is_not_there_is_left_alone(void)
{
    reset();
    queue(bank, 0, 4, 1);
    wire.version = 0; /* the peer restarted or has not started */
    peer_audio_pump();
    assert(wire.request == 0);
    wire.version = PEER_AUDIO_V8;
    peer_audio_pump();
    assert(wire.request == 1);
}

/* An owner that submitted and never polled (an abandoned reserve or clear) holds `outstanding`: a write, which only fills the ring, must still let the pump run, so it settles the
 * answered command (the answer waits under its ticket for a later poll). */
static void test_a_command_nobody_polls_does_not_stop_the_pump_once_a_write_settles_it(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest reserve = {PEER_AUDIO_POOL_RESERVE, 1u << 16 | 9, 44100, 0, 100};
    assert(peer_audio_info.submit(&reserve, 0, 0, &ticket) == DK_OK);
    peer_answers();
    queue(bank, 0, 4, 5);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_RESERVE); /* the answer is not the pump's to settle */
    peer_audio_settle_idle();                        /* what the next write of the store does */
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE && wire.pcm[0] == 5);
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK); /* the owner that comes back still hears it */
}

/* A STATS that the peer refused has no reply to copy: the poll does not hold the mailbox for one. */
static void test_a_refused_stats_command_does_not_hold_the_mailbox(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest stats = {PEER_AUDIO_STATS, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&stats, 0, 0, &ticket) == DK_OK);
    wire.result = PEER_AUDIO_NO_SPACE;
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_E_NOMEM);
    queue(bank, 0, 4, 9);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE && wire.pcm[0] == 9);
    wire.result = PEER_AUDIO_OK;
    peer_answers();
}

/* The peer restarted while a command nobody polled was outstanding: the command is gone, the transport takes commands again. */
static void test_a_command_lost_to_a_peer_restart_is_dropped_when_a_write_settles(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest free_query = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    wire.version = 0;
    peer_audio_settle_idle();
    wire.version = PEER_AUDIO_V8;
    wire.request = wire.response = 0;
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
}

/* A peer that is not there keeps a client waiting for the bound and then tells it once; the wait starts again after. */
static void test_a_peer_that_never_comes_back_is_reported_after_the_wait(void)
{
    reset();
    PeerAudioRequest free_query = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    uint32_t ticket;
    wire.version = 0;
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_E_BUSY);
    advance(minute - 1);
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_E_BUSY);
    advance(2);
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_E_DSP_XFER);
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_E_BUSY); /* a new wait */
    wire.version = PEER_AUDIO_V8;
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
}

/* A command the peer never answers is given up after the wait, so its owner stops polling. */
static void test_a_command_the_peer_never_answers_is_given_up(void)
{
    reset();
    PeerAudioRequest free_query = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    uint32_t ticket;
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    advance(minute - 1);
    assert(peer_audio_info.poll(ticket) == PEER_AUDIO_PENDING);
    advance(2);
    assert(peer_audio_info.poll(ticket) == DK_E_DSP_XFER);
    peer_answers(); /* the late answer finds nobody */
}

/* Writes hear it too: with the peer away for the wait, the ring would only fill; the settle reports it. */
static void test_a_write_hears_that_the_peer_is_away(void)
{
    reset();
    wire.version = 0;
    assert(peer_audio_settle_idle() == DK_OK);
    advance(minute + 1);
    assert(peer_audio_settle_idle() == DK_E_DSP_XFER);
    wire.version = PEER_AUDIO_V8;
    assert(peer_audio_settle_idle() == DK_OK);
}

/* The chunks queued for a peer that restarted are not sent to the new one: its pool is empty and a token of the new boot may equal an old one. */
static void test_the_queue_of_a_peer_that_restarted_is_dropped(void)
{
    reset();
    peer_audio_pump();
    (void)peer_audio_settle_idle(); /* the peer is up */
    queue(bank, 0, 4, 1);
    wire.version = 0;
    (void)peer_audio_settle_idle();
    wire.version = PEER_AUDIO_V8;
    wire.request = wire.response = 0;
    peer_audio_pump();
    assert(wire.request == 0 && !pump_holds(bank));
}

int main(void)
{
    test_the_interrupt_posts_one_chunk_when_the_peer_has_answered();
    test_a_command_about_the_entry_waits_for_its_chunks_and_others_do_not();
    test_the_interrupt_leaves_the_mailbox_to_a_command_nobody_has_polled();
    test_the_reply_words_of_a_command_are_safe_until_they_are_copied();
    test_cancelled_chunks_are_skipped_and_a_full_ring_refuses();
    test_a_peer_that_is_not_there_is_left_alone();
    test_a_command_nobody_polls_does_not_stop_the_pump_once_a_write_settles_it();
    test_a_refused_stats_command_does_not_hold_the_mailbox();
    test_a_command_lost_to_a_peer_restart_is_dropped_when_a_write_settles();
    test_a_peer_that_never_comes_back_is_reported_after_the_wait();
    test_a_command_the_peer_never_answers_is_given_up();
    test_a_write_hears_that_the_peer_is_away();
    test_the_queue_of_a_peer_that_restarted_is_dropped();
    return 0;
}
