#ifndef DK_PEER_AUDIO_PUMP_H
#define DK_PEER_AUDIO_PUMP_H

/* The pump: the chunks of a sample write wait in a ring on MAIN, and the block interrupt hands them to the peer, one for each audio frame.
 *
 * The peer takes at most one mailbox command in each of its audio frames (1500 a second, wire.h), and a write is one command, so a task that submits once a UI pass reaches 30 chunks
 * a second. The ring decouples the two: the task (the UI task, `sample_store_write`) fills slots as fast as the card reader gives PCM; the interrupt `peer_audio_pump` posts the
 * oldest slot whenever the peer has answered the previous command. The interrupt only copies words into the mailbox and moves the ring's tail: no call out, no card I/O, no module code
 * (docs/ARCHITECTURE.md "Calling module code"). It runs at the tail of the stock block interrupt (`cf.link.hook.block_isr.pump`, hooked by this module for the peer-CPU device).
 *
 * Who touches what. The ring is single producer (the task: `head`) and single consumer (the interrupt: `tail`); each counter is written by one side. The interrupt preempts the task and
 * never the reverse, so the task's flag (`in_submit`, transport.c) keeps the interrupt out of the mailbox while a task command is being posted, and a slot is the task's until its
 * `head` store. The task cancels the slots of an entry by writing their bank 0 before the interrupt gets to them; a slot the interrupt already took is on the wire. */

#include "transport.h"

enum { PUMP_SLOTS = 64 };

typedef struct PumpChunk {
    uint32_t bank; /* type << 16 | entry; 0: cancelled */
    uint32_t token, offset, frames;
    int16_t pcm[PEER_AUDIO_CHUNK_FRAMES]; /* folded mono words, as the wire carries them */
} PumpChunk;

/* Task: the next free slot to fill, or NULL while all slots are queued. Nothing is queued until `pump_commit`. */
PumpChunk *pump_begin(void);
/* Task: queue the slot `pump_begin` gave, now holding `frames` words, for the entry `bank` at its `token` and frame `offset`. */
void pump_commit(PumpChunk *slot, uint32_t bank, uint32_t token, uint32_t offset, uint32_t frames);
/* Task: does the ring hold a chunk of the entry `bank`? A command about the entry waits for them. */
bool pump_holds(uint32_t bank);
/* Task: drop the queued chunks of the entry `bank` (`pump_cancel`) or of every entry of a voice type (`pump_drop_type`). */
void pump_cancel(uint32_t bank);
void pump_drop_type(uint32_t type);
/* Task: the blocks the interrupt has run so far (1500 a second while the audio engine runs; wraps). The transport times its waits on it. */
uint32_t peer_audio_blocks(void);
/* Interrupt: post the oldest chunk if the mailbox is free. Once for each audio frame. */
void peer_audio_pump(void);

#endif
