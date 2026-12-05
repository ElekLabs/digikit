// Guard fixture (rig only): outputs the words the test put at _sp_in (the first _sp_n of them: 32, or 64 for a stereo block, which sets the track's stereo
// flag as a stereo machine does) so that the guard sees exactly one pattern of bit words. Entry as nan.s (R2 = track).

.SECTION/PM seg_pmco;
.GLOBAL _sp_render;
.EXTERN _dv_st;

_sp_render:
    R1 = DM(_sp_n);
    R0 = 64;
    COMP(R1, R0);
    IF NE JUMP _sp_mono;
    R3 = LSHIFT R2 BY 2;
    R5 = _dv_st;
    R5 = R5 + R3;
    I1 = R5;
    R3 = 1;
    DM(0, I1) = R3;                       // a stereo block: L here, R in the odd voice's buffer
_sp_mono:
    I0 = R8;
    I2 = _sp_in;
    LCNTR = R1, DO _sp_loop UNTIL LCE;
        R0 = DM(I2, M6);
_sp_loop: DM(I0, M6) = R0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.PKDATA _sp_n, 4;
.PKDATA _sp_in, 256;
