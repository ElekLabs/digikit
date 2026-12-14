// device-literals: allow
// The training targets with a profile and the binary each is trained on and used by: its manifest and features (the run-time ColdFire profile
// compiled in, switched off, so training builds what the launcher builds). dn2 trains on the desktop app; dt2 and both on coupled-run
// (`both` is also used by the desktop app, whose crate hashes match because coupled/Cargo.toml carries the features Tauri adds).
// Any other device (Syntakt) has no profile and builds plain.
const FEATURES = 'sharc,play,cf-profile';
const COUPLED = 'packages/emulator/coupled/Cargo.toml';

/** The name of the dn2 workload (the desktop app's `--pgo-train` run): part of the key and of the record of a training. */
export const APP_WORKLOAD = 'desktop-bin';

export const DESKTOP_MANIFEST = 'apps/desktop/src-tauri/Cargo.toml';

/**
 * The one owner of what differs between the profile ids; every other pgo file asks its target instead of comparing ids.
 *   trainsOn         'desktop' (the app's `--pgo-train` run) or 'coupled-run'
 *   needsDesktopDist the training needs the built desktop UI
 *   readyDirEnv      the variable that overrides the ready dir of the core; dspImageEnv, when set, names the packed DSP image directly
 *   planWorkload     the key of the workload plan the profile is keyed with (undefined: the fixed workload name)
 *   core             'launcher' (SHARC_GEN_DIR, else the default) or 'registered' (SHARC_GEN_DIR_<DEV>, else the core of the DSP image)
 *   cores            the device cores the target is built with, in order (`both`: the two engines)
 *   label            the prefix of the profile in messages
 */
export const TARGETS = {
  dn2: {
    manifest: DESKTOP_MANIFEST, features: FEATURES, trainsOn: 'desktop', needsDesktopDist: true,
    readyDirEnv: 'DIGI_EMU_READY_DIR', dspImageEnv: 'DIGI_EMU_DSP_IMAGE', planWorkload: undefined,
    core: 'launcher', cores: ['dn2'], label: '',
  },
  dt2: {
    manifest: COUPLED, features: FEATURES, trainsOn: 'coupled-run', needsDesktopDist: false,
    readyDirEnv: 'DIGI_EMU_READY_DIR_DT2', dspImageEnv: undefined, planWorkload: 'dt2',
    core: 'registered', cores: ['dt2'], label: 'DT2 ',
  },
  both: {
    manifest: COUPLED, features: FEATURES, trainsOn: 'coupled-run', needsDesktopDist: false,
    readyDirEnv: undefined, dspImageEnv: undefined, planWorkload: undefined,
    core: 'both', cores: ['dn2', 'dt2'], label: 'BOTH ',
  },
}; // prettier-ignore

/** @returns {typeof TARGETS[string]} the facts of a profile target */
export const targetOf = (device) => TARGETS[device];
