// alexdorfler/tekk: kick drum synth (port of TSS Kickforge). SDK machine contract (<dk/gen/machine.h>).
// note_on triggers the kick; render makes one 32-sample block (DK_OK); once env < 2^-10 the voice
// returns DK_DONE. State per voice (TK_STATE = 16 bytes = 4 words, cleared at note-on):
//   0 osc phase, 1 env, 2 punch env, 3 filter state (lp).
// Per sample: osc = sin(2 pi p); sub = sin(2 pi p/2)*SUB; punch = noise*punchEnv*PUNCH;
//   mix = osc+sub+punch; dr = CLIP(mix*(1+2*DRIVE), +-1.5); lp = lp + A(dr-lp), A = 0.05+TONE*0.9;
//   out = env*lp*(LEVEL*velocity); env *= decayCoeff = exp2(-0.3*DECAY); punchEnv *= 0.7;
//   oscPhase += inc, wrapped at 1.
// Sines use the folded degree-9 odd Taylor (|error| < 4e-6), as the SDK sine machine.
//
// Register map (Rn and Fn are the same register — the R/F prefix only picks the interpretation):
//   live:  F2=env  F4=filterA  F5=LEVEL*velocity  F6=PUNCH  F7=SUB  F8=DRIVE
//          F10=lp  F12=phase  F13=inc  F14=decayCoeff  F15=punchEnv
//   scratch: F0, F1, F3, F9, F11. Constants are reloaded into scratch as needed (Rn = imm sets Fn).
//   M6 = 1 (set by the adapter) drives the output store; the module never writes context registers.

#include "dk_machine.inc"
#define TK_STATE 16

.SECTION/PM seg_pmco;
.GLOBAL _tekk_render;
.GLOBAL _tekk_note_on;
.EXTERN _dv_exp2;

_tekk_render:
    I3 = R4; I2 = R8; I1 = R12;
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;                              // the output block
    // velocity -> F9 (folded into F5 below, then F9 is scratch)
    R0 = DM(DK_IN_W_VELOCITY, I2);
    F9 = FLOAT R0;
    R1 = 0x38010204; F9 = F9 * F1;        // 1/32512
    R1 = 0x3f800000; F9 = MIN(F9, F1);    // clamp to 1.0
    // params -> 0..1
    R0 = DM(0, I1); F10 = FLOAT R0; R1 = 0x38010204; F10 = F10*F1; R1 = 0x3f800000; F10 = MIN(F10,F1); // DECAY
    R0 = DM(1, I1); F11 = FLOAT R0; R1 = 0x38010204; F11 = F11*F1; R1 = 0x3f800000; F11 = MIN(F11,F1); // TONE
    R0 = DM(2, I1); F8 = FLOAT R0; R1 = 0x38010204; F8 = F8*F1; R1 = 0x3f800000; F8 = MIN(F8,F1);      // DRIVE
    R0 = DM(3, I1); F7 = FLOAT R0; R1 = 0x38010204; F7 = F7*F1; R1 = 0x3f800000; F7 = MIN(F7,F1);      // SUB
    R0 = DM(4, I1); F6 = FLOAT R0; R1 = 0x38010204; F6 = F6*F1; R1 = 0x3f800000; F6 = MIN(F6,F1);      // PUNCH
    R0 = DM(5, I1); F5 = FLOAT R0; R1 = 0x38010204; F5 = F5*F1; R1 = 0x3f800000; F5 = MIN(F5,F1);      // LEVEL
    // fold velocity into LEVEL so F9 is free scratch: F5 = LEVEL*velocity
    F5 = F5 * F9;
    // osc inc from pitch -> F13
    R0 = DM(DK_IN_W_PITCH, I2);
    F0 = FLOAT R0;
    R1 = 0x39aaaaab; F0 = F0 * F1;        // 1/(256*12)
    R1 = 0x41333333; F0 = MIN(F0, F1);    // 11.2
    R1 = 0; F0 = MAX(F0, F1);             // clamp >= 0
    CALL _dv_exp2;                        // F0 = 2^F0 (clobbers R0-R3)
    R1 = 0x39329a62; F13 = F0 * F1;       // INC0 = 440*2^(-69/12)/48000
    // decay coeff -> F14 = exp2(-0.3*DECAY)
    F0 = -F10;
    R1 = 0x3e99999a; F0 = F0 * F1;        // 0.3
    CALL _dv_exp2;
    F14 = PASS F0;
    // filter A -> F4 = 0.05 + TONE*0.9
    R1 = 0x3f666666; F4 = F11 * F1;       // TONE * 0.9
    R1 = 0x3d4ccccd; F4 = F4 + F1;        // + 0.05
    // load state
    R12 = DM(0, I3);                      // osc phase
    R2 = DM(1, I3);                       // env
    R15 = DM(2, I3);                      // punch env
    R10 = DM(3, I3);                      // filter state (lp)

    LCNTR = 32, DO _tekk_loop UNTIL LCE;
        // --- osc = sin(2 pi p) -> F0 ---
        R3 = 0x3e800000; F0 = CLIP F12 BY F3;  // clip phase to +-0.25
        F1 = F0 + F0;                          // 2*clip
        F0 = F1 - F12;                         // x' = 2*clip(p) - p
        F1 = F0 * F0;                          // y = x'^2
        R3 = 0x42283c1a; F11 = F3 * F1;        // a9 * y   (acc = F11, coef = F3)
        R3 = 0xc2996966; F11 = F11 + F3; F11 = F11 * F1;
        R3 = 0x42a335e3; F11 = F11 + F3; F11 = F11 * F1;
        R3 = 0xc2255de7; F11 = F11 + F3; F11 = F11 * F1;
        R3 = 0x40c90fdb; F11 = F11 + F3;       // poly(y)
        F0 = F0 * F11;                         // osc = sin(2 pi p)
        // --- sub = sin(2 pi p/2) * SUB -> F9 ---
        R1 = 0x3f000000; F9 = F12 * F1;        // p/2
        R1 = 0x3e800000; F3 = CLIP F9 BY F1;   // clip(p/2)
        F1 = F3 + F3;                          // 2*clip
        F9 = F1 - F9;                          // x'_sub = 2*clip - p/2
        F3 = F9 * F9;                          // y_sub
        R1 = 0x42283c1a; F11 = F1 * F3;        // a9 * y   (acc = F11, coef = F1)
        R1 = 0xc2996966; F11 = F11 + F1; F11 = F11 * F3;
        R1 = 0x42a335e3; F11 = F11 + F1; F11 = F11 * F3;
        R1 = 0xc2255de7; F11 = F11 + F1; F11 = F11 * F3;
        R1 = 0x40c90fdb; F11 = F11 + F1;       // poly_sub
        F9 = F9 * F11;                         // sin(2 pi p/2)
        F9 = F9 * F7;                          // * SUB
        // --- punch = noise * punchEnv * PUNCH -> F3 ---
        R1 = DM(_tekk_rng);                    // seed
        R3 = LSHIFT R1 BY 13;                  // t1
        R11 = R1 XOR R3;                       // seed ^ (seed<<13)
        R3 = -17;                              // right-shift count in a register
        R1 = LSHIFT R11 BY R3;                 // t2
        R3 = R11 XOR R1;                       // seed''
        R11 = LSHIFT R3 BY 5;                  // t3
        R1 = R3 XOR R11;                       // seed'''
        DM(_tekk_rng) = R1;                    // store the new seed
        R11 = -31;                             // FLOAT scale in a register
        F3 = FLOAT R1 BY R11;                  // noise [-1,1)
        F3 = F3 * F15;                         // * punchEnv
        F3 = F3 * F6;                          // * PUNCH
        // --- mix + drive -> F0 = dr ---
        F0 = F0 + F9;                          // osc + sub
        F0 = F0 + F3;                          // + punch = mix
        F11 = F8 + F8;                         // 2*DRIVE
        R1 = 0x3f800000; F11 = F11 + F1;       // 1 + 2*DRIVE
        F0 = F0 * F11;                         // mix * drive scale
        R3 = 0x3fc00000; F0 = CLIP F0 BY F3;   // soft clip to +-1.5
        // --- one-pole lowpass (tone) ---
        F11 = F0 - F10;                        // dr - lp
        F11 = F11 * F4;                        // * A
        F10 = F10 + F11;                       // lp += A(dr-lp)
        // --- out = env * lp * (LEVEL*velocity) -> F0 ---
        F0 = F10 * F2;                         // lp * env
        F0 = F0 * F5;                          // * LEVEL*velocity
        // --- advance state (per sample, inside the loop body) ---
        F12 = F12 + F13;                       // oscPhase += inc
        R3 = 0x3f800000; F1 = F12 - F3;        // phase - 1.0
        IF GE F12 = PASS F1;                   // wrap phase at 1
        F2 = F2 * F14;                         // env *= decayCoeff
        R11 = 0x3f333333; F15 = F15 * F11;     // punchEnv *= 0.7
_tekk_loop:
        DM(I0, M6) = R0;                       // write out (label carries the last body instruction)

    // save state (once per block)
    DM(0, I3) = R12;                           // osc phase
    DM(1, I3) = R2;                            // env
    DM(2, I3) = R15;                           // punch env
    DM(3, I3) = R10;                           // filter state

    // end: env < 2^-10 -> DK_DONE (env lives in F2 after the loop)
    R1 = 0x3a800000;                           // 2^-10
    F1 = PASS R1;
    COMP(F2, F1);
    IF LT JUMP _tekk_done;
    R0 = DK_OK;
    JUMP (M13, I13);
_tekk_done:
    R0 = DK_DONE;
    JUMP (M13, I13);

// note-on: reset the voice state (phase 0, env 1, punch env 1, filter 0). The adapter zeroes
// state_clear_bytes before calling this; the reset makes the voice deterministic on its own.
_tekk_note_on:
    I3 = R4;
    R0 = 0;
    DM(0, I3) = R0;                            // osc phase
    DM(3, I3) = R0;                            // filter state
    R1 = 0x3f800000;                           // 1.0
    DM(1, I3) = R1;                            // env
    DM(2, I3) = R1;                            // punch env
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.VAR _tekk_rng = 0x2545f491;                   // shared xorshift32 noise seed (kept nonzero)
.GLOBAL _tekk_desc;
.VAR _tekk_desc = DK_MAGIC;
.VAR _tekk_desc1 = DK_MACHINE_V1;
.VAR _tekk_desc2 = 6;                          // n_params: decay tone drive sub punch level
.VAR _tekk_desc3 = DK_MAX_VOICES;
.VAR _tekk_desc4 = TK_STATE;                   // state_bytes = 16
.VAR _tekk_desc5 = TK_STATE;                   // state_clear_bytes = 16
.VAR _tekk_desc6 = 2;                          // max_call_depth
.VAR _tekk_desc7 = 0;                          // stack_bytes