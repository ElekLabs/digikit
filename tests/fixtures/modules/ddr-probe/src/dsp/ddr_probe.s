// test/ddr-probe: fill the sample range with a pattern made from the address, then read it back again and again, a slice of DP_SLICE words in
// each block. With p0 (BAD) above 0, one word is written wrong before each pass after the first. The audio passes unchanged. The range is that of core/sample-pool (build/gen/range-dn2.inc), addressed through the NW32 alias.
//
// Each block stores one word in the module step (_dk_step); the four kinds repeat, each with its tag in bits 28 to 31:
//   1 ppppppp   passes that have been read back completely
//   2 eeeeeee   wrong words since the start
//   3 ooooooo   the word offset of the first wrong word plus 1 (0: none)
//   4 ooooooo   the word offset the probe is at; bit 27 is set while it fills
#include "dk_fx.inc"
#include "range-dn2.inc"

#define DP_SLICE 512
#define DP_WORDS (DSP_MEMORY_PAGES * 1024)
#define DP_KEY 0xA5C35A96
#define DP_NONE 0x7FFFFFFF
// The word that BAD writes wrong.
#define DP_BAD_AT 1234

.EXTERN _dk_step;

.SECTION/PM seg_pmco;
.GLOBAL _dp_process;

_dp_process:                              // R4 = state, R8 = dk_fx_in, R12 = parameter words (p0: BAD)
    I2 = R8;
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    LCNTR = DK_FX_BLOCK, DO _dp_cp UNTIL LCE;
        R0 = DM(I0, M6);
_dp_cp: DM(I1, M6) = R0;

    // one slice: R1 = word address, R2 = key; the last slice of a pass is shorter
    R1 = DM(_dp_pos);
    R0 = DSP_MEMORY_BASE_NW32;
    R1 = R1 + R0;
    I0 = R1;
    R2 = DP_KEY;
    R3 = DM(_dp_pos);
    R0 = DP_WORDS;
    R3 = R0 - R3;
    R0 = DP_SLICE;
    R3 = MIN(R3, R0);                     // the words of this slice
    R0 = DM(_dp_filled);
    R0 = PASS R0;
    IF NE JUMP _dp_verify;
    LCNTR = R3, DO _dp_fill UNTIL LCE;
        R0 = R1 XOR R2;
        R1 = R1 + 1;
_dp_fill: DM(I0, M6) = R0;
    JUMP _dp_advance;
_dp_verify:
    R0 = DM(_dp_pos);
    R0 = PASS R0;
    IF NE JUMP _dp_read;
    R0 = DM(_dp_passes);
    R0 = PASS R0;
    IF EQ JUMP _dp_read;
    I3 = R12;
    R0 = DM(0, I3);                       // p0, a float: 0 is all zero bits
    R0 = PASS R0;
    IF EQ JUMP _dp_read;
    R0 = DSP_MEMORY_BASE_NW32 + DP_BAD_AT;
    I3 = R0;
    R4 = DP_KEY;
    R0 = R0 XOR R4;
    R0 = NOT R0;
    DM(0, I3) = R0;
_dp_read:
    R4 = DM(_dp_bad);
    R8 = DM(_dp_first);
    LCNTR = R3, DO _dp_check UNTIL LCE;
        R0 = DM(I0, M6);
        R12 = R1 XOR R2;
        COMP(R0, R12);
        IF NE R8 = MIN(R8, R1);           // the lowest wrong address seen
        COMP(R0, R12);                    // a conditional compute sets the flags again
        IF NE R4 = R4 + 1;
_dp_check: R1 = R1 + 1;
    DM(_dp_bad) = R4;
    DM(_dp_first) = R8;
_dp_advance:
    R1 = DM(_dp_pos);
    R1 = R1 + R3;
    R0 = DP_WORDS;
    COMP(R1, R0);
    IF LT JUMP _dp_keep;
    R1 = 0;                               // the end of the range: the fill is done, or one more pass is read back
    R0 = DM(_dp_filled);
    R0 = PASS R0;
    IF EQ JUMP _dp_full;
    R0 = DM(_dp_passes);
    R0 = R0 + 1;
    DM(_dp_passes) = R0;
    JUMP _dp_keep;
_dp_full:
    R0 = 1;
    DM(_dp_filled) = R0;
_dp_keep:
    DM(_dp_pos) = R1;

    // the report word of this block
    R0 = DM(_dp_turn);
    R1 = R0 + 1;
    DM(_dp_turn) = R1;
    R1 = 3;
    R0 = R0 AND R1;
    IF EQ JUMP _dp_w1;
    R1 = 1;
    COMP(R0, R1);
    IF EQ JUMP _dp_w2;
    R1 = 2;
    COMP(R0, R1);
    IF EQ JUMP _dp_w3;
    R0 = DM(_dp_pos);
    R1 = DM(_dp_filled);
    R1 = PASS R1;
    IF NE JUMP _dp_w4;
    R0 = BSET R0 BY 27;
_dp_w4:
    R1 = 0x40000000;
    JUMP _dp_out;
_dp_w1:
    R0 = DM(_dp_passes);
    R1 = 0x10000000;
    JUMP _dp_out;
_dp_w2:
    R0 = DM(_dp_bad);
    R1 = 0x20000000;
    JUMP _dp_out;
_dp_w3:
    R0 = DM(_dp_first);
    R1 = DP_NONE;
    COMP(R0, R1);
    IF NE JUMP _dp_found;
    R0 = 0;
    JUMP _dp_w3t;
_dp_found:
    R1 = DSP_MEMORY_BASE_NW32 - 1;
    R0 = R0 - R1;
_dp_w3t:
    R1 = 0x30000000;
_dp_out:
    R0 = R0 OR R1;
    DM(_dk_step) = R0;
    R0 = DK_FX_OK;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _dp_desc;
.VAR _dp_desc = DK_FX_MAGIC;
.VAR _dp_desc1 = DK_FX_V1;
.VAR _dp_desc2 = 1;
.VAR _dp_desc3 = 4;
.VAR _dp_desc4 = 0;
.VAR _dp_desc5 = 0;
.GLOBAL _dp_pos; .VAR _dp_pos = 0;
.GLOBAL _dp_filled; .VAR _dp_filled = 0;
.GLOBAL _dp_passes; .VAR _dp_passes = 0;
.GLOBAL _dp_bad; .VAR _dp_bad = 0;
.GLOBAL _dp_first; .VAR _dp_first = 0x7FFFFFFF;
.GLOBAL _dp_turn; .VAR _dp_turn = 0;
