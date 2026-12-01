// dk_para.inc: a run-time machine offers a second note of its voice (PARA of core/voice-pool). Hand-written; DT2 device-test build only.
//
// DK_PARA_OFFER(ENTRY, STATE, SCRATCH);
//   In `render`, before it returns DK_OK: ENTRY (a code label) can add a second note to the block just written for the voice state in the
//   register STATE. SCRATCH, a data register, is lost. The machines dispatch (services/machines/dks/dsp/dispatch-dt2.s) clears the offer before
//   each render and, when the render returned DK_OK with an offer and core/voice-pool put a second note into the voice's frame slot, calls ENTRY
//   the way it calls render (I13 = the return address, M13 = 0, the registers pinned; JUMP; it returns with JUMP (M13, I13)) with R4 = STATE,
//   R8 = the note (5 words: 0 the generation, not 0, a new value starts the note; 1 the pitch, semitones << 8 as dk_voice_in.pitch; 2 the gain,
//   float32, velocity / 32512, 0 in the note's last block (fade out); 3 the level of the note's own amp envelope at the end of this block,
//   float32 (the track's AMP envelope from the note's own note-on and note-off; the entry ramps to gain x level over the block); 4 an offset,
//   float32, 0), R12 = the block. The entry adds into the block, before the voice's filter. A machine that offers nothing never gets a
//   second note (the pool steals instead).
//
// `_dk_para` (core/dsp-link, exported by core/dyndsp), 29 words: 0 the offer's entry, 1 its state, 2 the slots that offered in this block (the
// dispatch sets, core/voice-pool's DSP reports and clears), 3 the render's status, 4 .. 8 the note, 9 .. 24 per slot: a second note played in the
// last block (its fade-out is still due), 25 .. 28 the amp envelopes of the pair whose voice is rendered now, written by core/voice-pool's DSP
// before the render: 25 not 0 when 26 .. 28 hold, 26 the first note's gain at the end of the last block, 27 at the end of this one (the
// dispatch ramps the rendered block), 28 the second note's level (note word 3; 0: its envelope has ended, the note gets its last block).
#ifndef DK_PARA_INC
#define DK_PARA_INC
.EXTERN _dk_para;
#define DK_PARA_OFFER(ENTRY, STATE, SCRATCH) \
    SCRATCH = ENTRY; \
    DM(_dk_para) = SCRATCH; \
    DM(_dk_para + 4) = STATE
#endif
