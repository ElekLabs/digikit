/**
 * What the emulator runs, the one list of the modes: `sharc` is `digi-emud` with the SHARC+ peer (about three cores), `zero` the daemon without a DSP
 * (one core), `link` the daemon with a DSP link responder (`periph::link_peer`): no DSP code runs, the code channel is acknowledged and the heartbeat runs,
 * so a test that loads DSP-part modules but asserts no audio or DSP state runs at the speed of `zero`.
 */
export const EMULATOR_DSP_MODES = ['zero', 'sharc', 'link'] as const;
export type EmulatorDsp = (typeof EMULATOR_DSP_MODES)[number];

/** What a mode gives a test: the facts that other code branches on, so no list of mode names repeats them. */
export const DSP_MODE_FACTS: Record<EmulatorDsp, { acksCodeChannel: boolean; spawnsWithoutFirmware: boolean }> = {
  zero: { acksCodeChannel: false, spawnsWithoutFirmware: false },
  sharc: { acksCodeChannel: true, spawnsWithoutFirmware: false },
  link: { acksCodeChannel: true, spawnsWithoutFirmware: true },
};

/**
 * The mode of a test or a `dk:dev` call that names none: `link` runs the whole patched stack (code channel acknowledged, DSP-part services load) at about the cost of `zero`.
 * `sharc` only for a test that reads audio, PCM or a word the DSP wrote, with the reason beside the declaration; `zero` for a test whose subject is the
 * absence of a DSP (a refusal, a ColdFire-only boot), with that reason beside it.
 */
export const DEFAULT_DSP: EmulatorDsp = 'link';

/** Whether `dsp` is a mode of the list (`cold` is not: it is no emulator DSP mode). */
export const isEmulatorDsp = (dsp: string | undefined): dsp is EmulatorDsp => EMULATOR_DSP_MODES.some((m) => m === dsp);
