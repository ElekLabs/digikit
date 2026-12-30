// dk_playhead.inc: the playhead of a machine voice, where in its sample the voice is playing (docs/plans/syntakt-pages.md "Waveform page, all devices"). Hand-written.
//
// One word per block carries the position of ONE track, the one the ColdFire selected (window 3 word 3 of core/dsp-link, `playhead::Selection` of the runtime). A voice of that
// track publishes while it sounds; a voice of any other track pays four instructions and publishes nothing. The block tail copies the word into header word 2 of the reply
// record (byte +0x08) and clears it, so a voice that ended, was killed or whose module unloaded is not active: no voice stores in the next block, and its bit 31 is clear.
//
// The word: bit 31 active, bits 25 to 28 the slot, bits 0 to 24 the frame (the voice's cursor: an index into the sample, at the sample's own rate). Bits 29 and 30 are not the
// voice's: the block tail adds the generation of the ColdFire's selection to every word it copies, so the ColdFire can tell the answer for its selection from a word made for an
// earlier one. The slot is the module's own value (SHOT: the entry of the sample pool the voice latched, 0 to 15): the runtime carries four bits and does not read them. A frame past
// 0x1ffffff is clamped to it, never wrapped, and the runtime refuses it (`Error::Range`). `dkrt_abi::playhead::pack`, `stamped` and `unpack` are the ColdFire's one implementation of the
// same layout.
//
// A voice that has several notes of a track sounding (the Digitone II) takes a stamp at each note-on; the voice with the largest stamp of the block, the newest note, wins.
//
//   DK_PLAYHEAD_STAMP(REG);                                    at note-on: REG = the stamp of this note (1, 2, ...; keep it in the voice state). Four instructions.
//   DK_PLAYHEAD_SELECTED(SKIP, TRACK, T0);                    in render: jumps to SKIP when the voice's track is not the selected one. TRACK holds the track, T0 is scratch.
//                                                              Costs 4 instructions in every block of every voice that is not selected.
//   DK_PLAYHEAD_PUBLISH(SKIP, SLOT, FRAME, STAMP, T0, T1);    after DK_PLAYHEAD_SELECTED did not jump, while the voice sounds: stores the position unless a newer note of the block
//                                                              already did. SLOT, FRAME, STAMP hold the module's slot (0 to 15; the low four bits are taken), the cursor frame (not negative)
//                                                              and the stamp; T0 and T1 are scratch. A selected voice pays 11 instructions, one more than before.
//
// Use the three macros together or not at all; a module that uses them imports `_dk_playhead`, `_dk_playhead_age`, `_dk_playhead_sel` and `_dk_playhead_serial` (core/dyndsp).
// The caller writes the trailing ";". The SKIP label of a PUBLISH is its own: it can be the label that follows it.
#ifndef DK_PLAYHEAD_INC
#define DK_PLAYHEAD_INC

.EXTERN _dk_playhead;
.EXTERN _dk_playhead_age;
.EXTERN _dk_playhead_sel;
.EXTERN _dk_playhead_serial;

#define DK_PLAYHEAD_STAMP(REG) \
    REG = DM(_dk_playhead_serial); \
    REG = REG + 1; \
    DM(_dk_playhead_serial) = REG

// _dk_playhead_sel holds the selected track + 1, 0 when none: sel - 1 is the track, and -1 equals no track.
#define DK_PLAYHEAD_SELECTED(SKIP, TRACK, T0) \
    T0 = DM(_dk_playhead_sel); \
    T0 = T0 - 1; \
    COMP(T0, TRACK); \
    IF NE JUMP SKIP

#define DK_PLAYHEAD_PUBLISH(SKIP, SLOT, FRAME, STAMP, T0, T1) \
    T0 = DM(_dk_playhead_age); \
    COMP(STAMP, T0); \
    IF LT JUMP SKIP; \
    DM(_dk_playhead_age) = STAMP; \
    T0 = 0x1ffffff; \
    T1 = MIN(FRAME, T0); \
    T0 = LSHIFT SLOT BY 28; \
    T0 = LSHIFT T0 BY -3; \
    T1 = T1 OR T0; \
    T1 = BSET T1 BY 31; \
    DM(_dk_playhead) = T1

#endif
