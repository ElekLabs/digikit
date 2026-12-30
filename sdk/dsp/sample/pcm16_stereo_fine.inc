// The fine reader for planar packed PCM16 stereo: the reader of pcm16_stereo.inc, but a pitched note is read with six
// frames at twice the output rate and halved by a half-band filter, so that it aliases far less.
//
// _dk_sample_pcm16_stereo_fine / dk_sample_pcm16_stereo_fine.  (dsp/contract/call.inc convention, 32 outputs per plane)
//   R4  = [left, right] source bases, R8 = [left, right] output bases: as in _dk_sample_pcm16_stereo_linear.
//   R12 = the fine cursor: the six words of the sample cursor (start, end, index, fraction, rate, done + loop bit),
//         then DK_SAMPLE_FINE_STATE_WORDS words of the reader's own state. The caller zeroes the state at note-on.
//   Bounds, loop, reverse, done and the cursor after the block are those of the linear reader, bit for bit.
//
// WHICH WAY A NOTE IS READ
//   direct  while the rate is 1 or -1 with fraction 0 (the sample at its own pitch): the linear reader, exact frames.
//   fine    from the first block with any other rate or fraction, for the rest of the note.
//   A note that leaves the original pitch while it sounds gets one more direct block, in which the fine path takes its
//   history, and then one block that fades from the linear reader to the fine one.
//
// TIME   The fine way has no delay: an output is centred on the position that the linear reader takes for it, because
//   the reads run 11 half steps ahead of the cursor. When the rate changes, the half step of that block also carries the
//   change of the lead, so the path of the reads stays one line.
// EDGES  A frame outside [start, end) is read as the nearest frame inside, or, in a loop, as the frame the loop plays
//        there. So the end holds the last frame under the filter and a seam reads the looped signal; in a note's first
//        block the frames behind the one it starts on (start forward, end - 1 in reverse) are read as that frame, also in
//        a loop, and the note's history comes from the same reads. No frame outside is read. A caller that moves a loop's start
//        onto the cursor leaves two frames of room below it (three above in reverse), else the window behind the cursor
//        reads the loop's far end. A loop shorter than one output step is not wrapped for the reads; it ends the voice,
//        as in the linear reader.
// PITCH  Above +12 semitones the source has more than the output can carry and it aliases again, as the firmware's does.
// The scratch buffers are static and shared by all voices: the reader is not re-entrant.
//
// Needs "dsp/contract/call.inc", "dsp/sample/pcm16.inc" and "dsp/sample/pcm16_stereo.inc" before it (the last brings
// "dsp/sample/plane_address.inc" and "dsp/sample/cursor_wrap.inc", the two rules that the readers share).
// A LOOP OF ITS OWN AND A FADE   In a loop (bit 1 of done) the caller may write, behind the cursor, the first frame of the
//   loop (word DK_SAMPLE_FINE_LOOP) and the length of the fade in frames (DK_SAMPLE_FINE_FADE), as
//   <dk/sample/loop_piece.h> gives them; both 0: the loop begins at start, no fade, and nothing else changes. The note
//   starts at its cursor, and the loop is [first, end): a note that leaves it comes back to it. The fade goes over the last
//   `fade` frames of the loop (backwards the first) into the frames one loop length before (after) them, at equal power
//   (sample/loop_fade.inc: when a new one holds; sample/loop_reads.inc: what is read). Frames from first - fade forward and
//   up to end + fade backwards are read, so they must be frames of the sample. At the original pitch the frames outside the
//   fade are exact. In a note's first block a read of a loop with a fade may take the sample's own frames behind the
//   start (within first - fade forward, end + fade backwards), not the held one.
//   Accepted limits: 2,743 instructions added in the worst block, 3.5 KB of code and data.
// SIMD (dsp/util/simd.inc) in both stages; the reader keeps the S registers for its caller.
// Cost in instructions with the DK_CALL, stereo (mono is the same): 2,670 a block in range; about 4,000 worst measured (a
// block at a seam, or a loop as long as one output step); 3,930 for the block that fades. The linear reader: 747 in range,
// 4,336 worst. A note's first pitched block also reads its history, 22 reads: 3,430 in range, about 5,400 worst.

#include "dsp/filter/halfband_pair.inc"
#include "dsp/sample/sinc6_stream.inc"
#include "dsp/sample/loop_fade.inc"
#include "dsp/sample/loop_reads.inc"

// Words of the reader's state behind the cursor: 22 frames [left, right] of history, the mode, the last rate, then the
// loop and the fade (sample/loop_fade.inc: two words of the caller, four of the reader).
#define DK_SAMPLE_FINE_STATE_WORDS (46 + DK_LOOP_FADE_WORDS)
// The caller's words, counted from the cursor.
#define DK_SAMPLE_FINE_LOOP (6 + 46)
#define DK_SAMPLE_FINE_FADE (6 + 47)
#define DK_FINE_S_LOOP 46
// The history lies first: _dk_sinc6_stream writes one word behind its output, which falls on the mode here.
#define DK_FINE_S_MODE 44
#define DK_FINE_S_RATE 45
// The frames around the cursor that a read's six-frame window takes: a caller that moves a piece's edge onto the cursor
// leaves this room (see EDGES above).
#define DK_SAMPLE_FINE_FRAMES_BEHIND 2
#define DK_SAMPLE_FINE_FRAMES_AHEAD 3
// mode
#define DK_FINE_FRESH 0
#define DK_FINE_DIRECT 1
#define DK_FINE_WARMED 2
#define DK_FINE_ON 3
// words of _dk_fine_local
#define DK_FINE_L_CURSOR 0
#define DK_FINE_L_SOURCES 1
#define DK_FINE_L_OUTPUTS 2
#define DK_FINE_L_RATE 3
#define DK_FINE_L_STATE 4
#define DK_FINE_L_LAST_RATE 5
#define DK_FINE_L_MODE 6
#define DK_FINE_L_LOOPS 7
// the done word as the caller gave it: the linear reader writes it back without the loop bit
#define DK_FINE_L_DONE 8
#define DK_FINE_L_FADE 9
#define DK_FINE_L_NEXT_INDEX 10
#define DK_FINE_L_NEXT_FRAC 11
#define DK_FINE_L_NEXT_DONE 12
#define DK_FINE_L_COUNT 13
// the first frame of the loop; 1 when the reads are those of sample/loop_reads.inc
#define DK_FINE_L_FIRST 14
#define DK_FINE_L_OWN 15
// 1 in the first block of a note whose reads are those
#define DK_FINE_L_OPENING 16

// I5 = the locals (kept by the reader's callees). R12 = the cursor after a call.
#define DK_FINE_LINEAR(OUTS, CURSOR, RETURN_LABEL) \
    R4 = DM(DK_FINE_L_SOURCES, I5); \
    R8 = OUTS; \
    R12 = CURSOR; \
    DK_CALL(_dk_sample_pcm16_stereo_linear, RETURN_LABEL)

// LOAD_LO of DK_CURSOR_WRAP: the loop begins at its own first frame.
#define DK_FINE_LOAD_FIRST R12 = DM(DK_FINE_L_FIRST, I5)

// DST = the address of word N of the object at address ADDR, in ADDR's own address space. I4, M4 clobbered.
#define DK_FINE_WORD(DST, ADDR, N) \
    I4 = ADDR; \
    M4 = N; \
    MODIFY(I4, M4) (NW); \
    DST = I4

// N words from I0 to I8, one instruction each: a word is read two loops before it is written. Reads 2 words past the end.
#define DK_FINE_COPY(N, END_LABEL) \
    R0 = DM(I0, M6); \
    R2 = PASS R0, R0 = DM(I0, M6); \
    LCNTR = N, DO END_LABEL UNTIL LCE; \
END_LABEL: R2 = PASS R0, R0 = DM(I0, M6), PM(I8, M14) = R2

.SECTION/PM seg_pmco;
.GLOBAL _dk_sample_pcm16_stereo_fine;
.GLOBAL dk_sample_pcm16_stereo_fine.;
_dk_sample_pcm16_stereo_fine:
dk_sample_pcm16_stereo_fine.:
    DK_ENTER(33);
    DK_SAVE(2, R3);
    DK_SAVE(3, R5);
    DK_SAVE(4, R6);
    DK_SAVE(5, R7);
    DK_SAVE(6, R9);
    DK_SAVE(7, R10);
    DK_SAVE(8, R11);
    DK_SAVE(9, R13);
    DK_SAVE(10, R14);
    DK_SAVE(11, R15);
    R0 = I0;
    DK_SAVE(12, R0);
    R0 = I1;
    DK_SAVE(13, R0);
    R0 = I2;
    DK_SAVE(14, R0);
    R0 = I3;
    DK_SAVE(15, R0);
    R0 = I5;
    DK_SAVE(16, R0);
    R0 = M1;
    DK_SAVE(17, R0);
    R0 = M2;
    DK_SAVE(18, R0);
    R0 = I8;
    DK_SAVE(19, R0);
    // the S registers that the SIMD parts write (dsp/util/simd.inc)
    DK_SAVE(20, S0);
    DK_SAVE(21, S1);
    DK_SAVE(22, S2);
    DK_SAVE(23, S3);
    DK_SAVE(24, S4);
    DK_SAVE(25, S7);
    DK_SAVE(26, S8);
    DK_SAVE(27, S9);
    DK_SAVE(28, S10);
    DK_SAVE(29, S11);
    DK_SAVE(30, S12);
    DK_SAVE(31, S13);
    DK_SAVE(32, S5);
    DK_SAVE(33, S6);
    DK_SAVE(34, S14);
    I5 = _dk_fine_local;
    NOP; NOP; NOP;
    DM(DK_FINE_L_CURSOR, I5) = R12;
    DM(DK_FINE_L_SOURCES, I5) = R4;
    DM(DK_FINE_L_OUTPUTS, I5) = R8;
    I1 = R12;
    DK_FINE_WORD(R2, R12, 6);
    DM(DK_FINE_L_STATE, I5) = R2;
    I0 = R2;
    R14 = DM(4, I1);                      // rate
    R9 = DM(3, I1);                       // fraction
    DM(DK_FINE_L_RATE, I5) = R14;
    R0 = DM(5, I1);
    DM(DK_FINE_L_DONE, I5) = R0;
    R15 = DM(DK_FINE_S_MODE, I0);
    R13 = DM(DK_FINE_S_RATE, I0);         // the last block's rate
    DM(DK_FINE_L_MODE, I5) = R15;
    DM(DK_FINE_L_LAST_RATE, I5) = R13;
    CALL _dk_fine_take_loop;
    R9 = DM(3, I1);
    R14 = DM(DK_FINE_L_RATE, I5);
    R15 = DM(DK_FINE_L_MODE, I5);
    // Exact: rate 1 or -1 (Q16.16) on a whole frame.
    R9 = PASS R9;
    IF NE JUMP _dk_fine_pitched;
    R0 = ABS R14;
    R1 = 0x10000;
    COMP(R0, R1);
    IF NE JUMP _dk_fine_pitched;
    R1 = DK_FINE_DIRECT;
    COMP(R15, R1);
    IF GT JUMP _dk_fine_pitched;          // once fine, the note stays fine
    DM(DK_FINE_S_MODE, I0) = R1;
    DM(DK_FINE_S_RATE, I0) = R14;
    CALL _dk_fine_direct;
    JUMP _dk_fine_exit;
_dk_fine_pitched:
    R1 = DK_FINE_DIRECT;
    COMP(R15, R1);
    IF NE JUMP _dk_fine_sound;
    // The note leaves the original pitch: this block is still direct; take the history at the cursor it ends on.
    CALL _dk_fine_direct;
    CALL _dk_fine_valid;
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_exit;             // the voice ended in this block
    R13 = DM(DK_FINE_L_RATE, I5);
    CALL _dk_fine_prime;
    I0 = DM(DK_FINE_L_STATE, I5);
    R0 = DK_FINE_WARMED;
    R1 = DM(DK_FINE_L_RATE, I5);
    NOP; NOP;
    DM(DK_FINE_S_MODE, I0) = R0;
    DM(DK_FINE_S_RATE, I0) = R1;
    JUMP _dk_fine_exit;
_dk_fine_sound:
    CALL _dk_fine_valid;
    R0 = PASS R0;
    IF NE JUMP _dk_fine_playing;
    // Nothing to read: silence, and done (the loop bit is written back clear, as the linear reader does).
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R1 = 1;
    NOP; NOP;
    DM(5, I1) = R1;
    R7 = 0;
    CALL _dk_fine_silence;
    JUMP _dk_fine_exit;
_dk_fine_playing:
    R0 = 0;
    DM(DK_FINE_L_FADE, I5) = R0;
    R0 = DM(DK_FINE_L_MODE, I5);
    R0 = PASS R0;
    IF NE JUMP _dk_fine_has_history;
    CALL _dk_fine_begin;                  // the note starts pitched
_dk_fine_has_history:
    R0 = DM(DK_FINE_L_MODE, I5);
    R1 = DK_FINE_WARMED;
    COMP(R0, R1);
    IF NE JUMP _dk_fine_block;
    // The first fine block of a sounding note: the linear reader's block, on a copy of the cursor, to fade from.
    CALL _dk_fine_fades;
    DM(DK_FINE_L_FADE, I5) = R0;
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_block;
    I1 = DM(DK_FINE_L_CURSOR, I5);
    I0 = _dk_fine_copy;
    NOP; NOP;
    LCNTR = 6, DO _dk_fine_copy_end UNTIL LCE;
        R0 = DM(I1, M6);
_dk_fine_copy_end: DM(I0, M6) = R0;
    I0 = _dk_fine_fade_outs;
    DK_FINE_WORD(R0, _dk_fine_fade, 0);
    DM(0, I0) = R0;
    DK_FINE_WORD(R0, _dk_fine_fade, 32);
    DM(1, I0) = R0;
    // the direct way works on what the locals name: the copy, for this call
    R0 = DM(DK_FINE_L_CURSOR, I5);
    DM(_dk_fine_held_cursor) = R0;
    R0 = DM(DK_FINE_L_OUTPUTS, I5);
    DM(_dk_fine_held_outputs) = R0;
    R0 = _dk_fine_copy;
    DM(DK_FINE_L_CURSOR, I5) = R0;
    R0 = _dk_fine_fade_outs;
    DM(DK_FINE_L_OUTPUTS, I5) = R0;
    CALL _dk_fine_direct;
    R0 = DM(_dk_fine_held_cursor);
    DM(DK_FINE_L_CURSOR, I5) = R0;
    R0 = DM(_dk_fine_held_outputs);
    DM(DK_FINE_L_OUTPUTS, I5) = R0;
_dk_fine_block:
    // Where the cursor ends, first: a voice that ends in this block needs only the reads under its last outputs.
    CALL _dk_fine_advance;
    // The reads of this block start 11 half steps of the last rate ahead and take the change of the lead with them.
    CALL _dk_fine_loops;
    R13 = DM(DK_FINE_L_LAST_RATE, I5);
    R1 = 11;
    R0 = R1 * R13 (SSI);                  // lead, in 2^-17 frames
    R14 = DM(DK_FINE_L_RATE, I5);
    R2 = R14 - R13;
    R2 = R1 * R2 (SSI);
    R1 = LSHIFT R14 BY 6;
    R1 = R1 + R2;                         // step = (64 rate + 11 (rate - last)) in 2^-23 frames
    CALL _dk_fine_path;
    // history, then the 64 new frames behind it
    I0 = DM(DK_FINE_L_STATE, I5);
    I8 = _dk_fine_work;
    NOP; NOP; NOP;
    DK_FINE_COPY(44, _dk_fine_recall_end);
    I2 = _dk_fine_work;
    M2 = 44;
    NOP; NOP; NOP;
    MODIFY(I2, M2) (NW);
    CALL _dk_fine_seam;
    // 64 reads; 2 n when the voice ends after n outputs (the filter's later inputs only reach outputs that are zeroed).
    R8 = 64;
    R0 = DM(DK_FINE_L_NEXT_DONE, I5);
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_block_count;
    R8 = DM(DK_FINE_L_COUNT, I5);
    R8 = R8 + R8;
_dk_fine_block_count:
    CALL _dk_fine_reads;
    I5 = _dk_fine_local;
    I0 = DM(DK_FINE_L_OUTPUTS, I5);
    I1 = _dk_fine_work;
    NOP; NOP;
    I2 = DM(0, I0);
    I3 = DM(1, I0);
    CALL _dk_halfband_pair;
    I0 = _dk_fine_work;
    M2 = 128;                             // behind the 64 new frames: the last 22
    I4 = DM(DK_FINE_L_STATE, I5);
    MODIFY(I0, M2) (NW);
    NOP; NOP;
    R0 = I4;
    I8 = R0;
    DK_FINE_COPY(44, _dk_fine_keep_end);
    CALL _dk_fine_store;
    R0 = DM(DK_FINE_L_FADE, I5);
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_mixed;
    // out = direct + (m + 1) / 32 x (fine - direct)
    I0 = DM(DK_FINE_L_OUTPUTS, I5);
    I2 = _dk_fine_fade;
    R3 = -5;
    NOP;
    I1 = DM(0, I0);
    I3 = DM(1, I0);
    M2 = 32;
    R4 = 1;
    R5 = 1;
    NOP;
    LCNTR = 32, DO _dk_fine_mix_end UNTIL LCE;
        F6 = FLOAT R4 BY R3;
        F0 = DM(0, I1);
        F1 = DM(0, I2);
        F0 = F0 - F1;
        F0 = F0 * F6;
        F0 = F0 + F1, F2 = DM(M2, I2);
        DM(I1, M6) = F0;
        F1 = DM(0, I3);
        F1 = F1 - F2;
        F1 = F1 * F6;
        F1 = F1 + F2;
        DM(I3, M6) = F1;
        MODIFY(I2, M6) (NW);
_dk_fine_mix_end: R4 = R4 + R5;
_dk_fine_mixed:
    I0 = DM(DK_FINE_L_STATE, I5);
    R0 = DK_FINE_ON;
    R1 = DM(DK_FINE_L_RATE, I5);
    NOP; NOP;
    DM(DK_FINE_S_MODE, I0) = R0;
    DM(DK_FINE_S_RATE, I0) = R1;
_dk_fine_exit:
    DK_RETADDR;
    DK_RESTORE(R0, 12);
    I0 = R0;
    DK_RESTORE(R0, 13);
    I1 = R0;
    DK_RESTORE(R0, 14);
    I2 = R0;
    DK_RESTORE(R0, 15);
    I3 = R0;
    DK_RESTORE(R0, 17);
    M1 = R0;
    DK_RESTORE(R0, 18);
    M2 = R0;
    DK_RESTORE(R0, 19);
    I8 = R0;
    DK_RESTORE(R3, 2);
    DK_RESTORE(R5, 3);
    DK_RESTORE(R6, 4);
    DK_RESTORE(R7, 5);
    DK_RESTORE(R9, 6);
    DK_RESTORE(R10, 7);
    DK_RESTORE(R11, 8);
    DK_RESTORE(R13, 9);
    DK_RESTORE(R14, 10);
    DK_RESTORE(R15, 11);
    DK_RESTORE(S0, 20);
    DK_RESTORE(S1, 21);
    DK_RESTORE(S2, 22);
    DK_RESTORE(S3, 23);
    DK_RESTORE(S4, 24);
    DK_RESTORE(S7, 25);
    DK_RESTORE(S8, 26);
    DK_RESTORE(S9, 27);
    DK_RESTORE(S10, 28);
    DK_RESTORE(S11, 29);
    DK_RESTORE(S12, 30);
    DK_RESTORE(S13, 31);
    DK_RESTORE(S5, 32);
    DK_RESTORE(S6, 33);
    DK_RESTORE(S14, 34);
    DK_LEAVE(I5, 16);

// ---- private parts: I5 = the locals; R3, R5-R7, R9-R15, I0-I4 and M1-M4 are free to use ----

// The loop of this block: FIRST, OWN and OPENING, and what sample/loop_reads.inc is told. I1 = the cursor on return.
// A loop from start with no fade, asked and in force, is one test.
_dk_fine_take_loop:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    I4 = DM(DK_FINE_L_STATE, I5);
    M4 = DK_FINE_S_LOOP;
    NOP; NOP;
    MODIFY(I4, M4) (NW);
    R0 = 0;
    DM(DK_FINE_L_OWN, I5) = R0;
    DM(DK_FINE_L_OPENING, I5) = R0;
    R12 = DM(0, I1);
    DM(DK_FINE_L_FIRST, I5) = R12;
    R0 = DM(0, I4);                       // asked
    R1 = DM(1, I4);
    R2 = DM(4, I4);                       // the fade in force
    R3 = R0 OR R1;
    R3 = R3 OR R2;
    IF EQ RTS;
    R6 = DM(1, I1);
    R14 = DM(DK_FINE_L_RATE, I5);
    R15 = DM(DK_FINE_L_MODE, I5);
    R2 = DM(DK_FINE_L_DONE, I5);
    CALL _dk_loop_fade_take;
    DM(DK_FINE_L_FIRST, I5) = R0;
    DM(_dk_loop_reads_first) = R0;
    DM(_dk_loop_reads_fade) = R1;
    DM(_dk_loop_reads_inv) = R2;
    R3 = R0 - R12;
    R3 = R3 OR R1;
    IF EQ RTS;
    R3 = 1;
    DM(DK_FINE_L_OWN, I5) = R3;
    R15 = PASS R15;
    IF EQ DM(DK_FINE_L_OPENING, I5) = R3;
    RTS;

// The reads of a path: R8 of them into I2.
_dk_fine_reads:
    R0 = DM(DK_FINE_L_OPENING, I5);
    DM(_dk_loop_reads_opening) = R0;
    R0 = DM(DK_FINE_L_OWN, I5);
    R0 = PASS R0;
    IF EQ JUMP _dk_sinc6_stream;
    JUMP _dk_loop_reads;

// A block at the original pitch, from the cursor and into the outputs that the locals name: the linear reader; with a loop
// of its own or a fade, the frames are reads at phase 0 (exact) of the path, mixed like any others.
_dk_fine_direct:
    R0 = DM(DK_FINE_L_OWN, I5);
    R0 = PASS R0;
    IF NE JUMP _dk_fine_direct_reads;
    DK_FINE_LINEAR(DM(DK_FINE_L_OUTPUTS, I5), DM(DK_FINE_L_CURSOR, I5), _dk_fine_direct_done);
    RTS;
_dk_fine_direct_reads:
    CALL _dk_fine_valid;
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_direct_ended;
    CALL _dk_fine_advance;
    CALL _dk_fine_loops;
    R0 = 0;
    R1 = DM(DK_FINE_L_RATE, I5);
    R1 = LSHIFT R1 BY 7;                  // one frame a read, in 2^-23 frames
    CALL _dk_fine_path;
    I2 = _dk_fine_work;
    R8 = DM(DK_FINE_L_COUNT, I5);
    R8 = R8 + 1;
    R0 = -2;
    R8 = R8 AND R0;                       // an even count of reads
    CALL _dk_fine_reads;
    I5 = _dk_fine_local;
    I0 = DM(DK_FINE_L_OUTPUTS, I5);
    I3 = _dk_fine_work;
    R3 = -30;
    NOP;
    I1 = DM(0, I0);
    I2 = DM(1, I0);
    LCNTR = 32, DO _dk_fine_direct_float UNTIL LCE;
        R0 = DM(I3, M6);
        F0 = FLOAT R0 BY R3, R1 = DM(I3, M6);
        F1 = FLOAT R1 BY R3;
        DM(I1, M6) = F0;
_dk_fine_direct_float: DM(I2, M6) = F1;
    JUMP _dk_fine_store;
_dk_fine_direct_ended:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R1 = 1;
    NOP; NOP;
    DM(5, I1) = R1;
    R7 = 0;
    JUMP _dk_fine_silence;

// The cursor that _dk_fine_advance found, and silence behind the voice's last frame.
_dk_fine_store:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R0 = DM(DK_FINE_L_NEXT_INDEX, I5);
    R1 = DM(DK_FINE_L_NEXT_FRAC, I5);
    R2 = DM(DK_FINE_L_NEXT_DONE, I5);
    DM(2, I1) = R0;
    DM(3, I1) = R1;
    DM(5, I1) = R2;
    R7 = DM(DK_FINE_L_COUNT, I5);
    JUMP _dk_fine_silence;

// R0 = 1 when the cursor plays: not done, start < end, the index inside. Also I1 = the cursor, R12 = lo, R6 = hi.
_dk_fine_valid:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R0 = 0;
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R7 = DM(2, I1);
    R1 = DM(5, I1);
    R2 = 1;
    R1 = R1 AND R2;
    IF NE RTS;
    COMP(R12, R6);
    IF GE RTS;
    COMP(R7, R12);
    IF LT RTS;
    COMP(R7, R6);
    IF GE RTS;
    R0 = 1;
    RTS;

// LOOPS = the loop's length, end - first, when the reads wrap, else 0: the loop bit, 2 frames or more, and neither the rate
// nor the last rate steps over the whole loop. Leaves I1, R12 = start, R6 = end.
_dk_fine_loops:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R3 = 0;
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R0 = DM(DK_FINE_L_DONE, I5);
    R1 = 2;
    R0 = R0 AND R1;
    IF EQ JUMP _dk_fine_loops_set;
    R2 = DM(DK_FINE_L_FIRST, I5);
    R2 = R6 - R2;
    COMP(R2, R1);
    IF LT JUMP _dk_fine_loops_set;
    R0 = DM(DK_FINE_L_RATE, I5);
    R0 = ABS R0;
    R0 = LSHIFT R0 BY -16;
    COMP(R0, R2);
    IF GE JUMP _dk_fine_loops_set;
    R0 = DM(DK_FINE_L_LAST_RATE, I5);
    R0 = ABS R0;
    R0 = LSHIFT R0 BY -16;
    COMP(R0, R2);
    IF GE JUMP _dk_fine_loops_set;
    R3 = PASS R2;
_dk_fine_loops_set:
    DM(DK_FINE_L_LOOPS, I5) = R3;
    RTS;

// R0 = 1 when the block of a note that turns fine is faded from the linear reader: when the cursor stays well inside the
// piece over the block (8 frames and the reads' lead from both ends). At an end or a seam both readers are dear and the
// two differ only in the top of the spectrum, so there the fine way starts at once. R12 = lo, R6 = hi.
_dk_fine_fades:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R14 = DM(DK_FINE_L_RATE, I5);
    R13 = DM(DK_FINE_L_LAST_RATE, I5);
    R2 = DM(2, I1);
    R1 = ASHIFT R14 BY -11;               // frames the cursor moves in a block
    R1 = R1 + R2;
    R14 = ABS R14;
    R13 = ABS R13;
    R14 = MAX(R14, R13);
    R14 = LSHIFT R14 BY -13;
    R13 = 8;
    R14 = R14 + R13;                      // the margin
    R13 = MIN(R1, R2);
    R13 = R13 - R14;
    R0 = 0;
    COMP(R13, R12);
    IF LT RTS;
    R13 = MAX(R1, R2);
    R13 = R13 + R14;
    COMP(R13, R6);
    IF GT RTS;
    R0 = 1;
    RTS;

// The path of reads for _dk_sinc6_stream: from the cursor + R0 x 2^-17 frames, R1 x 2^-23 frames per read.
// Also the planes' byte addresses (see "Sample reads" in pcm16_stereo.inc) and the piece.
_dk_fine_path:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    I0 = DM(DK_FINE_L_SOURCES, I5);
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R7 = DM(2, I1);
    R9 = DM(3, I1);
    R9 = LSHIFT R9 BY 16;
    R3 = DM(DK_FINE_L_LOOPS, I5);
    R10 = ASHIFT R1 BY -23;
    R5 = LSHIFT R1 BY 9;
    R1 = ASHIFT R0 BY -17;
    R2 = LSHIFT R0 BY 15;
    R9 = R9 + R2;
    R7 = R7 + R1 + CI;
    R3 = PASS R3;
    IF EQ JUMP _dk_fine_placed;
    // Into the loop. Forward, frames below a first frame of its own are frames of their own, and so are those behind the
    // first block of a note that sample/loop_reads.inc reads: they stay.
    R2 = DM(DK_FINE_L_FIRST, I5);
    R0 = DM(DK_FINE_L_RATE, I5);
    R0 = PASS R0;
    IF LT JUMP _dk_fine_wrap_up;
    R0 = R2 - R12;
    R1 = DM(DK_FINE_L_OPENING, I5);
    R0 = R0 OR R1;
    IF NE JUMP _dk_fine_wrap_down;
_dk_fine_wrap_up:
    COMP(R7, R2);
    IF GE JUMP _dk_fine_wrap_high;
    R7 = R7 + R3;
    JUMP _dk_fine_wrap_up;
_dk_fine_wrap_high:
    R0 = DM(DK_FINE_L_RATE, I5);
    R0 = PASS R0;
    IF GE JUMP _dk_fine_wrap_down;
    R0 = DM(DK_FINE_L_OPENING, I5);
    R0 = PASS R0;
    IF NE JUMP _dk_fine_placed;
_dk_fine_wrap_down:
    COMP(R7, R6);
    IF LT JUMP _dk_fine_placed;
    R7 = R7 - R3;
    JUMP _dk_fine_wrap_down;
_dk_fine_placed:
    R13 = 0x40000000;                     // byte offset of the DDR alias
    R4 = 2;
    R14 = LSHIFT R12 BY -1;
    R0 = DM(0, I0);
    DK_PLANE_BYTE_ADDRESS(R0, R14, R4, R13, R1);
    I1 = R0;
    R0 = DM(1, I0);
    DK_PLANE_BYTE_ADDRESS(R0, R14, R4, R13, R1);
    I3 = R0;
    RTS;

// The stream's seam from the path: R13 = the loop length behind lo, R11 = what follows hi - 1. In a note's first block
// nothing has been played behind the frame it starts on, so there the frames behind are held, not looped.
_dk_fine_seam:
    R13 = PASS R3;
    R11 = R6 - 1;
    R3 = PASS R3;
    IF NE R11 = PASS R12;
    R0 = DM(DK_FINE_L_MODE, I5);
    R0 = PASS R0;
    IF NE RTS;                            // DK_FINE_FRESH is 0
    R0 = DM(DK_FINE_L_RATE, I5);
    R0 = PASS R0;
    IF LT JUMP _dk_fine_seam_back;
    R13 = 0;
    RTS;
_dk_fine_seam_back:
    R11 = R6 - 1;
    RTS;

// The history of a note that starts fine: the 22 reads before the first of its first block, in two runs.
_dk_fine_begin:
    R13 = DM(DK_FINE_L_RATE, I5);
    DM(DK_FINE_L_LAST_RATE, I5) = R13;
    // the 11 behind the frame the note starts on: nothing is looped there
    R0 = 0;
    DM(DK_FINE_L_LOOPS, I5) = R0;
    R1 = -11;
    R0 = R1 * R13 (SSI);
    R1 = LSHIFT R13 BY 6;
    CALL _dk_fine_path;
    I2 = DM(DK_FINE_L_STATE, I5);
    R8 = 11;
    CALL _dk_fine_seam;
    CALL _dk_sinc6_stream;
    I5 = _dk_fine_local;
    // the 11 from that frame on: a loop applies ahead
    CALL _dk_fine_loops;
    R13 = DM(DK_FINE_L_RATE, I5);
    R0 = 0;
    R1 = LSHIFT R13 BY 6;
    CALL _dk_fine_path;
    I2 = _dk_fine_work;
    R8 = 12;                              // sample/loop_reads.inc takes an even count: one read more than is kept
    CALL _dk_fine_seam;
    CALL _dk_fine_reads;
    I5 = _dk_fine_local;
    I0 = _dk_fine_work;
    DK_FINE_WORD(R0, DM(DK_FINE_L_STATE, I5), 22);
    I8 = R0;
    NOP; NOP; NOP;
    DK_FINE_COPY(22, _dk_fine_begin_end);
    RTS;

// The history from nothing: the 22 reads before the first of the next block, at the rate R13.
_dk_fine_prime:
    DM(DK_FINE_L_LAST_RATE, I5) = R13;
    CALL _dk_fine_loops;
    R13 = DM(DK_FINE_L_LAST_RATE, I5);
    R1 = -11;
    R0 = R1 * R13 (SSI);
    R1 = LSHIFT R13 BY 6;
    CALL _dk_fine_path;
    I2 = DM(DK_FINE_L_STATE, I5);
    R8 = 22;
    CALL _dk_fine_seam;
    CALL _dk_fine_reads;
    I5 = _dk_fine_local;
    RTS;

// The cursor over 32 outputs, as the linear reader moves it: into NEXT_INDEX, NEXT_FRAC and NEXT_DONE (the caller writes
// the cursor), and COUNT = how many of the outputs have a frame to read.
_dk_fine_advance:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R14 = DM(DK_FINE_L_RATE, I5);
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R2 = DM(2, I1);
    R9 = DM(3, I1);
    R15 = DM(5, I1);
    R11 = 0xffff;
    R7 = 32;
    // backwards in a loop the way out is below its first frame
    R1 = 2;
    R4 = R15 AND R1;
    IF EQ JUMP _dk_fine_advance_from;
    R14 = PASS R14;
    IF LT R12 = DM(DK_FINE_L_FIRST, I5);
_dk_fine_advance_from:
    // inside after all 32: the end point is enough, the path is one line
    R0 = LSHIFT R14 BY 5;
    R1 = ASHIFT R0 BY -16;
    R0 = R0 AND R11;
    R0 = R0 + R9;
    R3 = LSHIFT R0 BY -16;
    R3 = R3 + R2;
    R3 = R3 + R1;
    R0 = R0 AND R11;
    R13 = 0;
    COMP(R3, R12);
    IF LT JUMP _dk_fine_advance_left;
    COMP(R3, R6);
    IF LT JUMP _dk_fine_advance_store;
_dk_fine_advance_left:
    // A loop longer than one step never ends: the position is the end point taken back into the loop, whole lengths at a time.
    R1 = 2;
    R4 = R15 AND R1;
    IF EQ JUMP _dk_fine_search;
    R4 = DM(DK_FINE_L_FIRST, I5);
    R4 = R6 - R4;
    COMP(R4, R1);
    IF LT JUMP _dk_fine_walk;
    R1 = ABS R14;
    R1 = LSHIFT R1 BY -16;
    COMP(R1, R4);
    IF GE JUMP _dk_fine_walk;
_dk_fine_advance_down:
    COMP(R3, R6);
    IF LT JUMP _dk_fine_advance_up;
    R3 = R3 - R4;
    JUMP _dk_fine_advance_down;
_dk_fine_advance_up:
    COMP(R3, R12);
    IF GE JUMP _dk_fine_advance_store;
    R3 = R3 + R4;
    JUMP _dk_fine_advance_up;
// A voice that does not loop, ending in this block: the positions only go one way, so the last output inside is searched
// for by halves (five steps, whatever the output; the walk below takes each output in turn).
_dk_fine_search:
    R10 = ASHIFT R14 BY -16;
    R14 = R14 AND R11;
    R5 = R6 - 1;
    R7 = 0;                               // the last step known to be inside (0: the cursor itself)
    R13 = 16;
    LCNTR = 5, DO _dk_fine_search_end UNTIL LCE;
        R1 = R7 + R13;
        R3 = R1 * R10 (SSI);
        R3 = R3 + R2;
        R0 = R1 * R14 (UUI);
        R0 = R0 + R9;
        R4 = LSHIFT R0 BY -16;
        R3 = R3 + R4;
        R4 = MAX(R3, R12);
        R4 = MIN(R4, R5);
        COMP(R4, R3);
        IF EQ R7 = PASS R1;
_dk_fine_search_end: R13 = LSHIFT R13 BY -1;
    R7 = R7 + 1;                          // the step that leaves the piece, and the voice ends there
    R3 = R7 * R10 (SSI);
    R3 = R3 + R2;
    R0 = R7 * R14 (UUI);
    R0 = R0 + R9;
    R4 = LSHIFT R0 BY -16;
    R3 = R3 + R4;
    R0 = R0 AND R11;
    R13 = 1;
    JUMP _dk_fine_advance_store;
_dk_fine_walk:
    R10 = ASHIFT R14 BY -16;
    R14 = R14 AND R11;
    R3 = PASS R2;
    R0 = PASS R9;
    R7 = 0;
    R13 = 0;
_dk_fine_walk_step:
    R7 = R7 + 1;
    R0 = R0 + R14;
    R1 = LSHIFT R0 BY -16;
    R0 = R0 AND R11;
    R3 = R3 + R10;
    R3 = R3 + R1;
    COMP(R3, R12);
    IF LT JUMP _dk_fine_walk_out;
    COMP(R3, R6);
    IF LT JUMP _dk_fine_walk_next;
_dk_fine_walk_out:
    R2 = PASS R15;
    DK_CURSOR_WRAP(R3, R2, DK_FINE_LOAD_FIRST, R12, R6, R4, R1, _dk_fine_walk_wrap_up, _dk_fine_walk_wrapped, _dk_fine_walk_done);
_dk_fine_walk_next:
    R1 = 32;
    COMP(R7, R1);
    IF LT JUMP _dk_fine_walk_step;
    JUMP _dk_fine_advance_store;
_dk_fine_walk_done:
    R13 = 1;
_dk_fine_advance_store:
    DM(DK_FINE_L_NEXT_INDEX, I5) = R3;
    DM(DK_FINE_L_NEXT_FRAC, I5) = R0;
    DM(DK_FINE_L_NEXT_DONE, I5) = R13;
    DM(DK_FINE_L_COUNT, I5) = R7;
    RTS;

// Zero both outputs from frame R7 (0 to 32) on.
_dk_fine_silence:
    I0 = DM(DK_FINE_L_OUTPUTS, I5);
    R0 = 32;
    R0 = R0 - R7;
    IF LE RTS;
    M2 = R7;
    I1 = DM(0, I0);
    I2 = DM(1, I0);
    R1 = 0;
    NOP;
    MODIFY(I1, M2) (NW);
    MODIFY(I2, M2) (NW);
    LCNTR = R0, DO _dk_fine_silence_end UNTIL LCE;
        DM(I1, M6) = R1;
_dk_fine_silence_end: DM(I2, M6) = R1;
    RTS;

.SECTION/DM seg_dmda;
.VAR _dk_fine_work[174];                 // 22 history + 64 new frames [left, right], and one spare frame
.VAR _dk_fine_fade[64];
.VAR _dk_fine_fade_outs[2];
.VAR _dk_fine_copy[6];
.VAR _dk_fine_local[17];
.VAR _dk_fine_held_cursor;
.VAR _dk_fine_held_outputs;
