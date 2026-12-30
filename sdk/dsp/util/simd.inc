// SIMD on and off (PRM, Processing Elements, SIMD Mode): PEYEN, bit 21 of MODE1. The module contract keeps MODE1, so every
// path that turns SIMD on turns it off again, and it keeps S0 .. S15: a routine that computes under SIMD saves the S registers
// it writes and restores them.
// The change takes effect one instruction late: the instruction behind DK_SIMD_ON still runs on PEx alone and the one behind
// DK_SIMD_OFF still runs on both. Put there only an instruction that does the same either way (a NOP, a DAG modify, a load
// of a DAG register). An interrupt may come in between: the stock wrapper saves S0 .. S15 and the PEy accumulators and
// restores MODE1 (docs/findings/130-sharc-interrupt-save-set.md).
#ifndef DK_UTIL_SIMD_INC
#define DK_UTIL_SIMD_INC

#define DK_SIMD_ON BIT SET MODE1 0x200000
#define DK_SIMD_OFF BIT CLR MODE1 0x200000

#endif
