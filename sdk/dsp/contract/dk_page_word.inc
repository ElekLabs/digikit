// dk_page_word.inc: the page words, values of a machine's page for its DSP code that are no parameters (docs/plans/machine-page-words.md). Hand-written.
//
// `_dk_page_word` (core/dsp-link, exported by core/dyndsp) holds DK_PAGE_WORDS words for each of the 16 tracks: word i of track t is at byte
// `_dk_page_word + 32 t + 4 i`. The ColdFire sets them with dk_dsp_link_page_word_set (<dk/gen/imports.h>, runtime 0.13.5); they are 0 at the boot.
// A word is the module's own 32-bit value (no unit, no clamp). It arrives in the block tail, between two renders, so a render never reads a torn word;
// two words set one after the other may arrive a block apart (a module that needs several to change together latches them on a generation word it
// sets last). The track is word DK_IN_W_TRACK of dk_voice_in.
// The words belong to the track, not to the module: a machine sets every word it reads (another machine may have left its own there).
// Reading word i of the voice's track in a render (I2 = the voice input, a word address like the state pointer):
//     R0 = DM(DK_IN_W_TRACK, I2);   R0 = LSHIFT R0 BY 3;        // DK_PAGE_WORDS words a track
//     R1 = _dk_page_word;           R1 = LSHIFT R1 BY -2;       // the symbol is a byte address
//     R0 = R0 + R1;                 I1 = R0;                    R0 = DM(i, I1);
// Include this file once per module.
#ifndef DK_PAGE_WORD_INC
#define DK_PAGE_WORD_INC
.EXTERN _dk_page_word;
#define DK_PAGE_WORDS 8
#endif
