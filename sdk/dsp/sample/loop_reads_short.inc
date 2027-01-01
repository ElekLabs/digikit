// A short loop with a fade (sample/loop_reads.inc, a private part of it): the loop's frames copied into the window at
// half scale with the fade mixed in, the reads going round them, and the reads doubled.

#ifndef DK_SAMPLE_LOOP_READS_SHORT_INC
#define DK_SAMPLE_LOOP_READS_SHORT_INC

.SECTION/PM seg_pmco;
_dk_loop_reads_short:
    // The pieces of the fade lie where the step's sign says. Where the sample does not have them there (the step turned
    // round, see "way" in sample/loop_reads.inc), the reads stand still: 0 is forwards, -2^-23 frames backwards.
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF LT JUMP _dk_loop_reads_short_way_back;
    R0 = DM(_dk_loop_reads_first);        // forwards the pieces begin at first - fade
    R1 = DM(_dk_loop_reads_fade);
    COMP(R0, R1);
    IF GE JUMP _dk_loop_reads_short_way_kept;
    R0 = -1;
    DM(_dk_loop_reads_step) = R0;
    R0 = -512;
    DM(_dk_loop_reads_step_frac) = R0;
    JUMP _dk_loop_reads_short_way_kept;
_dk_loop_reads_short_way_back:
    R0 = DM(_dk_loop_reads_end);          // backwards they end at end + fade
    R1 = DM(_dk_loop_reads_fade);
    R0 = R0 + R1;
    R1 = DM(_dk_loop_reads_frames);
    COMP(R0, R1);
    IF LE JUMP _dk_loop_reads_short_way_kept;
    R0 = 0;
    DM(_dk_loop_reads_step) = R0;
    DM(_dk_loop_reads_step_frac) = R0;
_dk_loop_reads_short_way_kept:
    R0 = DM(_dk_loop_reads_pl);
    DM(_dk_sinc6_base_l) = R0;
    R0 = DM(_dk_loop_reads_pr);
    DM(_dk_sinc6_base_r) = R0;
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    R3 = DM(_dk_loop_reads_len);
    R13 = PASS R3;
    R11 = PASS R12;
    R4 = R12 - 1;
    R4 = R4 - 1;
    R0 = 5;
    R2 = R3 + R0;
    CALL _dk_sinc6_window;                // I1, I3 = frame 0 of the window
    // the window holds the signal at half scale, so that the mix of two loud places does not clip
    I0 = _dk_sinc6_window_l;
    CALL _dk_loop_reads_halve;
    I0 = _dk_sinc6_window_r;
    CALL _dk_loop_reads_halve;
    R0 = I1;
    DM(_dk_loop_reads_wl) = R0;
    R0 = I3;
    DM(_dk_loop_reads_wr) = R0;
    // frame by frame: PEx and PEy a frame apart, both two frames a round
    R3 = DM(_dk_loop_reads_inv);
    R1 = R3 + R3;
    R0 = PASS R3;                         // PEy's first frame: one step in
    CALL _dk_loop_curve;
    S8 = R8;
    S9 = R9;
    S10 = R10;
    S11 = R11;
    S12 = R12;
    S13 = R13;
    R0 = DM(_dk_loop_reads_step);
    R0 = ASHIFT R0 BY -31;
    R1 = R3 + R3;
    R0 = R0 AND R1;                       // PEx's first frame: none in forward, two steps in backwards
    CALL _dk_loop_curve;
    R2 = DM(_dk_loop_reads_fade);
    R15 = PASS R2;                        // the mixer takes exactly these frames
    R4 = DM(_dk_loop_reads_len);
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF LT JUMP _dk_loop_reads_short_back;
    M4 = 2;
    R0 = DM(_dk_loop_reads_end);
    R0 = R0 - R2;                         // the first frame of the fade
    R1 = R0 - R4;                         // and the one that comes in with it
    JUMP _dk_loop_reads_short_mix;
_dk_loop_reads_short_back:
    M4 = -2;
    R0 = DM(_dk_loop_reads_first);
    R0 = R0 + R2;
    R0 = R0 - 1;
    R0 = R0 - 1;
    R1 = R0 + R4;
_dk_loop_reads_short_mix:
    R0 = R0 + R0;                         // bytes: of the frame that goes out,
    R1 = R1 + R1;                         // and of the one that comes in
    R2 = DM(_dk_loop_reads_pl);
    R4 = R2 + R0;
    I0 = R4;                              // both from the planes, at full scale
    R4 = R2 + R1;
    I1 = R4;
    R2 = DM(_dk_loop_reads_pr);
    R4 = R2 + R0;
    I2 = R4;
    R4 = R2 + R1;
    I3 = R4;
    R2 = DM(_dk_loop_reads_wl);
    R2 = R2 + R0;
    I4 = R2;                              // the mixed frames, into the window
    R2 = DM(_dk_loop_reads_wr);
    R2 = R2 + R0;
    I5 = R2;
    CALL _dk_loop_mix_frames;
    CALL _dk_loop_reads_sides;
    R15 = _dk_sinc6_table;
    R14 = 6;
    R8 = DM(_dk_loop_reads_left);
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    R10 = DM(_dk_loop_reads_step);
    R5 = DM(_dk_loop_reads_step_frac);
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    R3 = DM(_dk_loop_reads_len);
    I1 = DM(_dk_loop_reads_wl);
    I3 = DM(_dk_loop_reads_wr);
    I2 = DM(_dk_loop_reads_out);
    CALL _dk_sinc6_around;
    // the reads back to full scale
    I0 = DM(_dk_loop_reads_out);
    I4 = I0;
    R0 = DM(_dk_loop_reads_left);
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R0, DO _dk_loop_reads_double_end UNTIL LCE;
        R1 = DM(I0, M4);
        R1 = R1 + R1;
_dk_loop_reads_double_end: DM(I4, M4) = R1;
    DK_SIMD_OFF;
    RTS;

// The loop's len + 5 frames in the window plane at I0, halved in place (one more when that is odd).
_dk_loop_reads_halve:
    I4 = I0;
    R0 = DM(_dk_loop_reads_len);
    R1 = 6;
    R0 = R0 + R1;
    R0 = LSHIFT R0 BY -1;
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R0, DO _dk_loop_reads_halve_end UNTIL LCE;
        R0 = DM(I0, M4) (SWSE);
        R0 = ASHIFT R0 BY -1;
_dk_loop_reads_halve_end: DM(I4, M4) = R0 (SW);
    DK_SIMD_OFF;
    RTS;

// The frames beside the mixed loop. On the loop's own side (ahead) they repeat it; behind it lie the sample's own, within
// the limits and halved: forwards the 2 before first, backwards the 3 from end.
_dk_loop_reads_sides:
    CALL _dk_loop_reads_limits;           // R12, R6: the frames that may be read
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF LT JUMP _dk_loop_reads_sides_back;
    R4 = DM(_dk_loop_reads_end);          // 3 behind the loop repeat its first
    R2 = DM(_dk_loop_reads_first);
    R8 = 3;
    CALL _dk_loop_reads_repeat;
    R4 = DM(_dk_loop_reads_first);
    R4 = R4 - 1;
    R4 = R4 - 1;
    R8 = 2;
    JUMP _dk_loop_reads_own;
_dk_loop_reads_sides_back:
    R4 = DM(_dk_loop_reads_first);        // 2 before the loop repeat its last
    R4 = R4 - 1;
    R4 = R4 - 1;
    R2 = DM(_dk_loop_reads_end);
    R2 = R2 - 1;
    R2 = R2 - 1;
    R8 = 2;
    CALL _dk_loop_reads_repeat;
    R4 = DM(_dk_loop_reads_end);
    R8 = 3;
    JUMP _dk_loop_reads_own;

// R8 frames of the window from frame R4 on, each a copy of the one at R2 on: in order, so a loop shorter than R8 repeats.
_dk_loop_reads_repeat:
    I0 = DM(_dk_loop_reads_wl);
    CALL _dk_loop_reads_repeat_plane;
    I0 = DM(_dk_loop_reads_wr);
_dk_loop_reads_repeat_plane:
    M2 = R2;
    M4 = R4;
    I4 = MODIFY(I0, M2) (SW);
    I5 = MODIFY(I0, M4) (SW);
    LCNTR = R8, DO _dk_loop_reads_repeat_end UNTIL LCE;
        R0 = DM(I4, M6) (SWSE);
_dk_loop_reads_repeat_end: DM(I5, M6) = R0 (SW);
    RTS;

// R8 frames of the sample from frame R4 on into the window, held into [R12, R6) and halved.
_dk_loop_reads_own:
    I0 = DM(_dk_loop_reads_wl);
    I1 = DM(_dk_loop_reads_pl);
    CALL _dk_loop_reads_own_plane;
    I0 = DM(_dk_loop_reads_wr);
    I1 = DM(_dk_loop_reads_pr);
_dk_loop_reads_own_plane:
    R1 = PASS R4;
    R5 = R6 - 1;
    LCNTR = R8, DO _dk_loop_reads_own_end UNTIL LCE;
        R2 = MAX(R1, R12);
        R2 = MIN(R2, R5);
        M2 = R2;
        M4 = R1;
        I3 = MODIFY(I1, M2) (SW);
        I5 = MODIFY(I0, M4) (SW);
        R0 = DM(M5, I3) (SWSE);
        R0 = ASHIFT R0 BY -1;
        DM(M5, I5) = R0 (SW);
_dk_loop_reads_own_end: R1 = R1 + 1;
    RTS;

#endif
