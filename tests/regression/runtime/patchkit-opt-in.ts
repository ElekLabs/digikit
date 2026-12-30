/** The prebuilt patchkit of the opt-in proofs (`DIGI_PATCHKIT_BIN`); undefined skips them. */
export const optInPatchkit = (): string | undefined => process.env.DIGI_PATCHKIT_BIN;
