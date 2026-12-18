#include "../src/main/peer_link.h"
#include "../src/main/pump.h"
#include "../src/main/transport.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h> /* DK_OK */
#include <assert.h>
#include <string.h>

/* Host test of the pump (src/main/pump.c) over the real transport (transport.c) and a fake mailbox. `peer_answers` stands for the peer's audio frame (response := request), and
 * `peer_audio_pump` for the block interrupt. */

static PeerAudioWire wire;
volatile PeerAudioWire *const peer_audio_mailbox = &wire;

/* MAIN's link (peer_link.c) is real; the clock is a counter and the reconcile of the owners a stub (it has tests of its own). A "beat" is one audio frame of the peer plus one UI pass. */
static uint32_t blocks;
uint32_t dkrt_blocks(void)
{
    return blocks;
}
static unsigned reconciles;
void peer_reconcile_begin(void)
{
    ++reconciles;
}
int32_t peer_reconcile_step(void)
{
    return 0;
}

static void beat(void)
{
    ++wire.heartbeat;
    ++blocks;
    peer_link_poll();
}

static void link_up(void)
{
    for (unsigned i = 0; i < 6 && peer_link_state() != PEER_LINK_RUNNING; ++i)
        beat();
    assert(peer_link_state() == PEER_LINK_RUNNING);
}

static void reset(void)
{
    memset(&wire, 0, sizeof(wire));
    wire.version = PEER_AUDIO_V10;
    wire.epoch = 1;
    link_up();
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
    peer_link_poll();
    peer_audio_pump();
    assert(wire.request == 0);
    wire.version = PEER_AUDIO_V10;
    link_up(); /* the same epoch moves again: the peer kept its state */
    peer_audio_pump();
    assert(wire.request == 1);
}

/* An owner that never comes back must not stall the pump: the service of the UI pass settles its answered command, keeps the answer for a later poll and frees the mailbox. */
static void test_an_answered_command_that_nobody_polls_is_settled_by_the_service(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest free_query = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&free_query, 0, 0, &ticket) == DK_OK);
    peer_answers();
    wire.generation = 99;
    queue(bank, 0, 4, 0);
    peer_audio_service(); /* the first pass gives the owner its chance */
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_FREE);
    peer_audio_service(); /* a whole pass and no poll */
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE);
    assert(peer_audio_info.poll(ticket) == DK_OK && peer_audio_reply_token() == 99);
}

/* A reply that is polled and not copied (the owner got an error and left) does not hold the pump for ever. */
static void test_a_held_reply_that_nobody_copies_is_released_by_the_service(void)
{
    reset();
    uint32_t ticket;
    PeerAudioRequest stats = {PEER_AUDIO_STATS, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&stats, 0, 0, &ticket) == DK_OK);
    peer_answers();
    assert(peer_audio_info.poll(ticket) == DK_OK);
    queue(bank, 0, 4, 5);
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_STATS); /* held for the copy */
    peer_audio_service();
    peer_audio_pump();
    assert(wire.command == PEER_AUDIO_POOL_WRITE);
}

/* A command is stamped with the epoch it was sent under: after the peer restarts, neither its pending ticket nor an answer that was kept for its owner is an answer. */
static void test_an_answer_of_another_epoch_is_dropped(void)
{
    reset();
    uint32_t pending, kept;
    PeerAudioRequest request = {PEER_AUDIO_POOL_FREE, 0, 0, 0, 0};
    assert(peer_audio_info.submit(&request, 0, 0, &kept) == DK_OK);
    peer_answers();
    assert(peer_audio_info.submit(&request, 0, 0, &pending) == DK_OK); /* settles `kept` */
    assert(kept != pending);
    /* the peer restarts: new epoch, request and response words start again */
    memset(&wire, 0, sizeof(wire));
    wire.epoch = 2;
    peer_link_poll();
    assert(peer_link_state() == PEER_LINK_LOST);
    wire.version = PEER_AUDIO_V10;
    link_up();
    assert(peer_link_state() == PEER_LINK_RUNNING && peer_link_epoch() == 2);
    wire.request = wire.response = pending; /* even a word that looks like its answer */
    assert(peer_audio_info.poll(pending) == PEER_AUDIO_RESTARTED);
    assert(peer_audio_info.poll(kept) == PEER_AUDIO_RESTARTED);
    assert(peer_audio_info.poll(kept) == DK_E_NOT_FOUND);
    assert(peer_audio_info.submit(&request, 0, 0, &pending) == DK_OK);
}

int main(void)
{
    test_the_interrupt_posts_one_chunk_when_the_peer_has_answered();
    test_a_command_about_the_entry_waits_for_its_chunks_and_others_do_not();
    test_the_interrupt_leaves_the_mailbox_to_a_command_nobody_has_polled();
    test_the_reply_words_of_a_command_are_safe_until_they_are_copied();
    test_cancelled_chunks_are_skipped_and_a_full_ring_refuses();
    test_a_peer_that_is_not_there_is_left_alone();
    test_an_answered_command_that_nobody_polls_is_settled_by_the_service();
    test_a_held_reply_that_nobody_copies_is_released_by_the_service();
    test_an_answer_of_another_epoch_is_dropped();
    return 0;
}
