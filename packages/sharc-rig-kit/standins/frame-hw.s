// The stand-in of core/dsp-voice's `_dv_frame_hw` for the FX rig: R0 = halfword R0 of the frame copy. Halfword 108 is the song's tempo times 120
// (docs/findings/195-song-tempo-on-the-dsp.md) and reads 120 BPM, the others read 0. It clobbers R0-R2 and I4, as the real one does.
.SECTION/PM seg_pmco;
.GLOBAL _dv_frame_hw;
_dv_frame_hw:
    R1 = 108;
    COMP(R0, R1);
    R0 = 0;
    R2 = 14400;
    IF EQ R0 = R2;
    R1 = 0x7fc00001;
    R2 = R1;
    I4 = R1;
    RTS;
