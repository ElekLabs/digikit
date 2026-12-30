// The words of an effect row of core/fx, for the TypeScript tests. The product names them in `dkrt_abi::dsp` (FXW_*) and
// services/fx/dks/dsp/fx-rows.inc; the row's description is runtime/platform/fx/module.toml.
export const ROW_WORDS = 24;
export const PC = 0;
export const DESC = 1;
export const STATE = 2;
export const ENABLED = 3;
/** The first of the eight parameter words. */
export const P0 = 4;
/** The smoother's control word, behind the parameter words. */
export const CONTROL = 12;
export const MIX = 13;
export const DIS = 14;
export const NFAULT = 17;
export const ROUTE = 18;
/** The first of the four words of send amounts. */
export const AMT0 = 19;
export const WAS = 23;
