// dk_track_word.inc: one 32-bit value per track from a machine's render to its page (docs/plans/machine-ui-word.md). Hand-written.
//
// DK_TRACK_WORD_STORE(IREG, TRACK, VALUE, SCRATCH);
//   Store VALUE (not 0) as this block's word of track TRACK. TRACK is a register that holds word DK_IN_W_TRACK of dk_voice_in (0 to 15);
//   the macro does not check it. IREG is a DAG1 index register, SCRATCH a data register; both are lost. 9 instructions, no flags kept.
//
// core/dsp-link's block tail copies the words of a block in which a machine stored one into the reply record and clears them, so a value
// lives one block. The page reads it with dk_dsp_link_track_word (<dk/gen/imports.h>). The meaning is the machine's; 0 means "no value"
// (a playhead stores its cursor + 1). The caller writes the trailing ";". Include this file once per module.
#ifndef DK_TRACK_WORD_INC
#define DK_TRACK_WORD_INC
.EXTERN _dk_track_word;
#define DK_TRACK_WORD_STORE(IREG, TRACK, VALUE, SCRATCH) \
    SCRATCH = _dk_track_word; \
    SCRATCH = LSHIFT SCRATCH BY -2; \
    SCRATCH = SCRATCH + TRACK; \
    IREG = SCRATCH; \
    NOP; \
    NOP; \
    NOP; \
    DM(0, IREG) = VALUE; \
    DM(_dk_track_word + 64) = SCRATCH
#endif
