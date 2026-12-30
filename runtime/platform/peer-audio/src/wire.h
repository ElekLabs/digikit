#ifndef DK_PEER_AUDIO_WIRE_H
#define DK_PEER_AUDIO_WIRE_H

#include <stddef.h>
#include <stdint.h>
#include "../build/gen/layout.h"

enum {
    /* The version word is 'DPA' in its high three bytes and the wire version in the low byte. Any other word (0, the stock firmware's 0xBEEF fill of the shared window, a RAM-test
     * pattern) is a peer that has not started this protocol yet, not an incompatible one. */
    PEER_AUDIO_MAGIC = 0x44504100,
    PEER_AUDIO_MAGIC_MASK = 0xffffff00,
    PEER_AUDIO_V10 = PA_WIRE_VERSION,
    PEER_AUDIO_CHUNK_FRAMES = PA_CHUNK_FRAMES,
    PEER_AUDIO_BLOCK_FRAMES = 32,
    PEER_AUDIO_TRACKS = PA_DIGITAL_TRACKS,
    PEER_AUDIO_GAIN_ONE = 256,
    PEER_AUDIO_RENDERER_WORDS = PA_RENDERER_SLOT_BYTES / 2,
    PEER_AUDIO_VOICE_TYPES = PA_VOICE_TYPES,
    PEER_AUDIO_VOICE_RANGES = PA_VOICE_RANGES,
    PEER_AUDIO_POOL_ENTRIES = PA_POOL_ENTRIES,
    PEER_AUDIO_HEAP_BYTES = PA_HEAP_BYTES,
};

/* The playhead_select word (below): the track + 1 in bits 0 to 4 and the generation of MAIN's selection in bits 29 and 30, the same layout as `dkrt_abi::playhead::Selection::wire`
 * (a test of the runtime reads these numbers). The answer word carries the generation in the same bits. */
#define PEER_PLAYHEAD_TRACK_MASK 0x1fu
#define PEER_PLAYHEAD_GENERATION_MASK 0x60000000u

/* Version 10 gave the two spare words (`reserved`, zero until then) the playhead: `playhead_select` is MAIN's word (the track + 1 whose voice position is wanted in bits 0 to 4, 0 for none, and the generation of the selection in bits 29 and 30), `playhead` the receiver's answer (the word the voice of that track keeps in its state, peer/payload.h version 4, or 0, with the generation of the selection added in every frame). MAIN writes the selection and clears the answer in one step, the receiver writes the answer once in every frame after the voices ran: the word of the selected track while that track's voice runs (not after a kill, an end, a retire or a change of the voice), else 0. The receiver zeroes both at each start (the new epoch), so an answer of an earlier boot never outlives it; MAIN applies its selection again when it reads a selection that is not the one it holds (core/peer-audio `playhead.h`). A word carries the generation of the selection it answers, so MAIN refuses an answer made for an earlier selection. Nothing is copied for a track that is not selected.
 * Version 9 added the boot epoch and the frame counter next to the version word (`epoch`, `heartbeat`; MAIN's PeerLink, src/main/peer_link.h, is their only reader). Version 8 moved the voice counters out of the window (finding 172: the window repeats every 4 KB, so a block at window 0x1000 aliased the stock frame data at 0): the peer keeps
 * them in its own state and the STATS command (20) copies the block into the reply. Version 7 removed VOICE_BIND (12): a track plays the voice of its machine type. The peer reads the type byte of every digital track from the stock frame
 * each block (the high byte of word 0 of the track's PeerVoiceWords, finding 173) and plays the voice installed for that machine type on the track's lane; a
 * track whose type changes starts from a clear voice; a machine type that had a voice once and has none now plays silence; every other type is the stock machine.
 *
 * Numbers 1 to 4, 8, 9 and 12 are unused (3 and 4 belonged to the selected-track player, 1, 2, 8 and 9 to the PCM banks; see version 6 below; 5 to 7 are the renderer
 * slot commands that remain). The peer answers PEER_AUDIO_INVALID to a number it does not know.
 * The renderer slot commands only stage code now: no frame calls a staged renderer.
 *
 * The voice commands (version 4) carry a voice type in `bank`: 1 .. PEER_AUDIO_VOICE_TYPES, the
 * slot of the voice arena. Words are 16 bit, offsets and
 * counts of VOICE_WRITE are in words.
 *   VOICE_WRITE    type, generation (non-zero), offset, count (1 .. chunk): stage a chunk of the
 *                  packed voice (peer/payload.h) of an inactive type.
 *   VOICE_INSTALL  type, generation of the staged payload, count = its words: check the header,
 *                  take the 16 range words from pcm[0 .. 16) (eight minimum, then eight maximum)
 *                  as the machine's [[param]] ranges, make the voice playable. With count 0 it
 *                  installs the silent type instead: no code, one voice per track, the ranges
 *                  are ignored, the host never calls it and its tracks play silence. The silent
 *                  type keeps the type reserved; retire it and install again to give it code.
 *                  An installed type answers IN_USE: retire it first. offset bits 8 .. 15 (1 .. 255,
                  required): the machine type of the voice, the byte of the frame that selects it; another
                  slot that holds the same machine type refuses the install (INVALID). offset bit 0 (0
                  otherwise): the
                  owner of the type's sample pool installs again, and the pool a retire with offset 1
                  kept is the install's pool: its published entries are visible in the new voices'
                  tables when the pool geometry (pool_offset, pool_entries) is the kept one, and
                  nothing is kept otherwise. offset 0 empties the pool of the type, as before.
 *   VOICE_RETIRE   type: its voices end, the slot is free (the tracks of its machine type play
 *                  silence). Completes in one frame. It empties the type's pool, except with
                  offset 1: MAIN keeps the pool of a type for its owner's next install (the pool
                  belongs to the owner, not to one install); the pool commands refuse the type
                  meanwhile. An install that does not adopt the kept pool, or a retire with
                  offset 0, empties it.
 *   VOICE_COUNT    count = 1 or 0: the voice counters run (and are cleared) or stop; offset is
 *                  the overrun threshold in timer ticks for the voices of one type in one frame,
 *                  0 for none. The counters are read with STATS.
 *   STATS          no arguments: the peer copies its PeerAudioStats block (the counters of VOICE_COUNT and the guard) into the first words of pcm[], big-endian 32-bit words, as the
 *                  answer. A reply to read at once: the next command overwrites it.
 *
 * The pool commands (version 5, the peer side of SampleStore, peer/pool.h) name a sample by `bank` =
 * type << 16 | index (a voice type 1 .. PEER_AUDIO_VOICE_TYPES with a pool, an index below its
 * pool_entries). They answer PEER_AUDIO_INVALID for a type that is not installed or has no pool, an index
 * out of range or a call that does not match the entry's state.
 *   POOL_RESERVE   generation = rate in Hz (non-zero), count = frames (non-zero): claim heap space for a
 *                  mono PCM16 sample of that length. An entry that is not free is replaced (see
 *                  peer/pool.h): the old sample is hidden at once and the new one takes its space.
 *                  PEER_AUDIO_NO_SPACE when the heap has no
 *                  room or the old sample commands hold it. The peer answers the token of the load in
 *                  `generation` (non-zero, a new one on every reserve).
 *   POOL_WRITE     generation = token, offset = frames written so far, count (1 .. chunk): store mono
 *                  PCM16 frames from pcm[], in order, inside the reserved frames.
 *   POOL_PUBLISH   generation = token: every reserved frame must be written. The entry becomes visible to
 *                  the voices of the type from the next frame, and the command is answered after that.
 *   POOL_CLEAR     the entry is empty and silent at once; its space is released at the end of
 *                  the frame, whatever voices run. An entry with nothing in it answers
 *                  PEER_AUDIO_OK.
 *   POOL_FREE      no entry (bank 0): the largest run of heap space a reserve could be placed in now, in mono frames, answered in `generation`. The run is the one the first-fit
                  placement sees: the space of an entry that is still being released at the end of the frame is not free yet. Changes nothing.
 *
 * Version 6 removed the commands of the two PCM banks (1 WRITE, 2 PUBLISH, 8 CLEAR_SAMPLE, 9 SUSPEND_NOTES) and the mailbox words that reported the published bank: the samples service
 * uses the pool. The peer answers PEER_AUDIO_INVALID to those numbers. */
enum PeerAudioCommand {
    PEER_AUDIO_WRITE_RENDERER = PA_CMD_WRITE_RENDERER,
    PEER_AUDIO_ACTIVATE_RENDERER = PA_CMD_ACTIVATE_RENDERER,
    PEER_AUDIO_RETIRE_RENDERER = PA_CMD_RETIRE_RENDERER,
    PEER_AUDIO_VOICE_WRITE = PA_CMD_VOICE_WRITE,
    PEER_AUDIO_VOICE_INSTALL = PA_CMD_VOICE_INSTALL,
    PEER_AUDIO_VOICE_RETIRE = PA_CMD_VOICE_RETIRE,
    PEER_AUDIO_VOICE_COUNT = PA_CMD_VOICE_COUNT,
    PEER_AUDIO_POOL_RESERVE = PA_CMD_POOL_RESERVE,
    PEER_AUDIO_POOL_WRITE = PA_CMD_POOL_WRITE,
    PEER_AUDIO_POOL_PUBLISH = PA_CMD_POOL_PUBLISH,
    PEER_AUDIO_POOL_CLEAR = PA_CMD_POOL_CLEAR,
    PEER_AUDIO_POOL_FREE = PA_CMD_POOL_FREE,
    PEER_AUDIO_STATS = PA_CMD_STATS,
};

enum PeerAudioReply {
    PEER_AUDIO_OK = PA_REPLY_OK,
    PEER_AUDIO_INVALID = PA_REPLY_INVALID,
    PEER_AUDIO_IN_USE = PA_REPLY_IN_USE,
    PEER_AUDIO_NO_SPACE = PA_REPLY_NO_SPACE,
};

/* MAIN writes request last. The peer writes response last. MAIN leaves the command and PCM alone
 * until both words match. All words have the native big-endian representation on both CPUs. */
typedef struct PeerAudioWire {
    uint32_t version;
    uint32_t request;
    uint32_t response;
    uint32_t command;
    uint32_t bank;
    uint32_t generation;
    uint32_t offset;
    uint32_t count;
    int32_t result;
    uint32_t
        epoch; /* the boot epoch (version 9): the receiver writes it before the version word at each start; the peer events generation, never 0 */
    uint32_t
        heartbeat; /* the receiver's frame counter (version 9): advances once for each audio frame while the receiver runs */
    uint32_t
        playhead_select; /* MAIN's (version 10): the track + 1 whose playhead is published (bits 0 to 4), 0 for none, and the generation of the selection (bits 29, 30); the receiver zeroes it at each start */
    uint32_t
        playhead; /* the receiver's (version 10): the playhead word of the selected track (peer/payload.h) or 0, with the generation of the selection (bits 29, 30); written once in each frame, zeroed at each start */
    int16_t pcm[PEER_AUDIO_CHUNK_FRAMES];
    uint32_t voice_types;  /* bit n - 1 is set while voice type n is installed */
    uint32_t voice_starts; /* voices the host has started, counted always */
    uint32_t renderer_generation;
} PeerAudioWire;

_Static_assert(sizeof(PeerAudioWire) == 512, "peer audio mailbox fits in window 0x600..0x7ff");

/* The counters of one voice type, in the statistics block that the STATS command returns (the feed of
 * dk_voice_stats). Times are ticks of the peer timer (PA_TIMER). `calls` counts every note_on and
 * render call; `max_block` is the most one frame spent on the type; `overruns` counts frames above
 * the VOICE_COUNT threshold. `faults` counts always, the others only while the counters run. */
typedef struct PeerVoiceCounters {
    uint32_t calls, sum, max_call, max_block, overruns, faults;
} PeerVoiceCounters;

typedef struct PeerAudioStats {
    uint32_t frames;   /* frames seen while the counters run */
    uint32_t disabled; /* bit n - 1 is set while the guard has disabled type n */
    PeerVoiceCounters type[PEER_AUDIO_VOICE_TYPES];
} PeerAudioStats;

_Static_assert(sizeof(PeerAudioStats) <= sizeof(((PeerAudioWire *)0)->pcm),
               "the STATS reply fits pcm[]");
_Static_assert(sizeof(PeerAudioStats) % 4 == 0, "the STATS reply is whole words");

/* The peer events (docs/INSTRUMENTATION.md "Peer events"): a versioned record area in the link window at PA_EVENTS (the peer's address; MAIN's is PA_MAIN_EVENTS),
 * 80 bytes in the gap below the mailbox that the stock code leaves alone (finding 172). The peer writes everything but `enable`, which MAIN writes: MAIN sets it while a log sink
 * listens and clears it when none does. The boot record is written by `peer_audio_entry` (entry.s) and the receiver once for each boot, always, whatever `enable` says (a boot
 * that fails does so before any debug module can turn the events on); the ring is written by the receiver only while `enable` is set. MAIN's drain
 * (src/main/events.c) turns new steps and records into PEER_STAGE and PEER_EVENT events of the runtime's log.
 *
 * The boot steps; the word `step` is the last one reached and `detail[step - 1]` holds what the step records:
 *   1 ENTERED       the entry's own program counter (the receiver runs in place until step 2)
 *   2 COPIED        the receiver is copied to PA_RECEIVER and read back: 0, or the address of the first halfword that does not read back as written
 *   3 CLEARED       the state area PA_STATE .. PA_PCM is cleared and read back: 0, or the address of the first word that is not zero
 *   4 JUMPING       the stack pointer the stock entry will see
 *   5 FIRST_RENDER  the receiver's first call from the stock audio interrupt: the mailbox address it was given
 *   6 READY         the mailbox version word written (PEER_AUDIO_V10) and read back from the window
 * A record is {code, a, b, c}; `head` counts the records ever written (the slot of record n is n mod PEER_EVENT_SLOTS, a power of two). */
enum {
    PEER_EVENTS_MAGIC = PA_EVENTS_MAGIC,
    PEER_EVENTS_VERSION = PA_EVENTS_VERSION,
    PEER_CPU_PEER = PA_EVENTS_CPU_PEER,
    PEER_CPU_SHARC = 2, /* reserved for the SHARC's own record area */
    PEER_BOOT_STEPS = 6,
    PEER_EVENT_SLOTS = (PA_EVENTS_BYTES - 48) / 16,
};

enum PeerBootStep {
    PEER_STEP_ENTERED = 1,
    PEER_STEP_COPIED = 2,
    PEER_STEP_CLEARED = 3,
    PEER_STEP_JUMPING = 4,
    PEER_STEP_FIRST_RENDER = 5,
    PEER_STEP_READY = 6,
};

/* The codes of a ring record of the receiver. */
enum PeerEventCode {
    PEER_EVENT_GUARD =
        1, /* the voice guard saw a fault: a = voice type, b = faults in the guard window, c = 1 when it silenced the type */
    PEER_EVENT_NO_PLAYHEAD =
        2, /* the selected track plays a voice that declares no playhead (an ABI 3 payload, or no `<prefix>_playhead`): a = voice type, b = track; once for each install */
};

typedef struct PeerEventRecord {
    uint32_t code;
    uint32_t arg[3];
} PeerEventRecord;

typedef struct PeerAudioEvents {
    uint32_t magic;       /* PEER_EVENTS_MAGIC, written last by the boot */
    uint32_t version_cpu; /* PEER_EVENTS_VERSION << 16 | the writer's cpu id (PEER_CPU_PEER) */
    uint32_t
        generation; /* counts up at each boot of the peer; a new one restarts the step and the ring */
    uint32_t enable; /* MAIN's word: non-zero while a log sink listens */
    uint32_t step;
    uint32_t detail[PEER_BOOT_STEPS];
    uint32_t head;
    PeerEventRecord ring[PEER_EVENT_SLOTS];
} PeerAudioEvents;

_Static_assert(sizeof(PeerAudioEvents) <= PA_EVENTS_BYTES, "the peer events fit their window area");
_Static_assert(PEER_EVENT_SLOTS >= 1 && (PEER_EVENT_SLOTS & (PEER_EVENT_SLOTS - 1)) == 0,
               "the ring has a power of two slots");
/* entry.s writes the boot record by these offsets. */
_Static_assert(offsetof(PeerAudioEvents, version_cpu) == 4 &&
                   offsetof(PeerAudioEvents, generation) == 8 &&
                   offsetof(PeerAudioEvents, enable) == 12 &&
                   offsetof(PeerAudioEvents, step) == 16 &&
                   offsetof(PeerAudioEvents, detail) == 20 && offsetof(PeerAudioEvents, head) == 44,
               "entry.s and the receiver agree on the layout of the peer events");

#endif
