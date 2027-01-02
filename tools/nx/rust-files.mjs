// The Rust files `cargo fmt` reaches in CI (`workspace:rust-fmt`): the crates of CRATES and the runtime crate. One owner for the crate
// list, rust-fmt.mjs's cargo mode (crates) and file mode (the pre-commit hook, via `checkedByCi`). The crates under services/ are in it by
// rule (service-crates.mjs); the others are named.
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serviceCrates } from './service-crates.mjs';

const NAMED =
  `elektron-native-boot sharc-peer digi-wasm-core coldfire device-profile dt2-firmware-loader emmc-card periph live-audio
machine patchkit dkupload dkports dkpatchrecord sharc-rt plusdrive-format dksample sharc-fast-wasm sharc-fast-cl sharc-native sharc-rig sharc-gen
sharc-stats bootstrap-emu digi-control digi-engine digi-coupled dkmidi dkbulk dkui-host dkmenu-host digiemu-desktop dkheader module-tables dkrt-sdk dkrt-abi
dkrt-fit dkdevice-model patchkit-gen dkrt-menu-list dkrt-lifecycle dkrt-link dkrt-parameters dkrt-svc-rt dkrt-test-support dkrt-service-suite`.split(
    /\s+/,
  );
export const CRATES = [...NAMED, ...serviceCrates(resolve(dirname(fileURLToPath(import.meta.url)), '../..'))];
export const RUNTIME_MANIFEST = 'runtime/core/src/rs/Cargo.toml';

const packageName = (toml) => toml.match(/^\[package\][^[]*?^\s*name\s*=\s*"([^"]+)"/ms)?.[1] ?? null;

/**
 * Whether CI's `cargo fmt --check` covers a Rust file: the nearest Cargo.toml with a [package] is a crate of CRATES or the runtime
 * crate. `read(dir)` returns that directory's Cargo.toml text or null. A crate cargo fmt skips (dkfw, outside the list) is not covered.
 */
export function checkedByCi(file, read) {
  for (let d = dirname(file); ; d = dirname(d)) {
    const toml = read(d);
    const name = toml === null ? null : packageName(toml);
    if (name !== null) return CRATES.includes(name) || `${d}/Cargo.toml` === RUNTIME_MANIFEST;
    if (d === dirname(d) || d === '.') return false;
  }
}
