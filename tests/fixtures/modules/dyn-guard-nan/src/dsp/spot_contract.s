// Guard fixture (rig only): a machine of the SDK contract whose render outputs the 32 words the test put at _sp_in, so that the guard sees exactly one
// pattern of bit words (the contract twin of spot.s). Same entry symbols as nan.s: the rig takes the module's spec and swaps this source in.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _gn_render;
.GLOBAL _gn_note_on;

_gn_render:
    I1 = R8;
    R0 = DM(DK_IN_W_OUT, I1);
    I0 = R0;
    I2 = _sp_in;
    LCNTR = 32, DO _gn_loop UNTIL LCE;
        R0 = DM(I2, M6);
_gn_loop: DM(I0, M6) = R0;
    R0 = DK_OK;
    JUMP (M13, I13);

_gn_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.GLOBAL _gn_desc;
.VAR _gn_desc = DK_MAGIC;
.VAR _gn_desc1 = DK_MACHINE_V1;
.VAR _gn_desc2 = 0;
.VAR _gn_desc3 = DK_MAX_VOICES;
.VAR _gn_desc4 = 8;
.VAR _gn_desc5 = 0;
.VAR _gn_desc6 = 0;
.VAR _gn_desc7 = 0;
.PKDATA _sp_in, 128;
