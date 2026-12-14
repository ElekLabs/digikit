// The training targets with a profile and the binary each is trained on and used by: its manifest and features (the run-time ColdFire profile
// compiled in, switched off, so training builds what the launcher builds). dn2 trains on the desktop app; dt2 and both on coupled-run
// (`both` is also used by the desktop app, whose crate hashes match because coupled/Cargo.toml carries the features Tauri adds).
// Any other device (Syntakt) has no profile and builds plain.
const FEATURES = 'sharc,play,cf-profile';
const COUPLED = 'packages/emulator/coupled/Cargo.toml';

/** The name of the dn2 workload (the desktop app's `--pgo-train` run): part of the key and of the record of a training. */
export const APP_WORKLOAD = 'desktop-bin';

export const DESKTOP_MANIFEST = 'apps/desktop/src-tauri/Cargo.toml';

export const TARGETS = {
  dn2: { manifest: DESKTOP_MANIFEST, features: FEATURES },
  dt2: { manifest: COUPLED, features: FEATURES },
  both: { manifest: COUPLED, features: FEATURES },
};
