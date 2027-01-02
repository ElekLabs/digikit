// The PLAY word of the SHARC voice: the assembly form of shot_play_of (src/shot_play.h).
//
// _shot_play_of (private entry: CALL, returns with RTS): R3 = the PLAY word. Returns R3 = the mode 0 .. 3 (0 REV, 1 REV.L,
// 2 FWD.L, 3 FWD; 4 and 5 are FWD) and R1 = 1 for a loop with loop points (6 is mode 1, 7 is mode 2). Clobbers R9.

#ifndef SHOT_PLAY_INC
#define SHOT_PLAY_INC

.SECTION/PM seg_pmco;
.GLOBAL _shot_play_of;
_shot_play_of:
    R3 = LSHIFT R3 BY -8;
    R9 = 7;
    R3 = MIN(R3, R9);
    R1 = 0;
    R9 = 6;
    COMP(R3, R9);
    IF LT JUMP _shot_play_of_plain;
    R1 = 1;                               // REV.L and FWD.L that begin at LOOP and fade by XFD
    R9 = 5;
    R3 = R3 - R9;
    RTS;
_shot_play_of_plain:
    R9 = 3;
    R3 = MIN(R3, R9);                     // 4 and 5: FWD
    RTS;

#endif
