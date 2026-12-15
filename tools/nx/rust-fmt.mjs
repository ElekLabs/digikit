// The Rust formatting check and fixer: `cargo fmt` over the workspace crates and the runtime crate, or `rustfmt` over given files.
// Usage: node tools/nx/rust-fmt.mjs [--check] [FILE.rs...]
//   no files: cargo fmt (--check with --check) on CRATES and the runtime crate; dkfw is left out, its crate root is generated.
//   files:    rustfmt with the edition and rustfmt.toml of each file's crate (rust-edition.mjs), as cargo fmt resolves them; this is
//             the pre-commit form. rustfmt follows a file's `mod` lines, so a changed crate root formats its children.
// CI's `workspace:rust-fmt` runs `--check`; `mise run fmt:rust` fixes.
import { spawnSync } from 'node:child_process';
import { rustfmtArgs } from './rust-edition.mjs';

const CRATES =
  `elektron-native-boot sharc-peer digi-wasm-core coldfire device-profile dt2-firmware-loader emmc-card periph live-audio
machine patchkit dkupload dkports sharc-rt plusdrive-format dksample sharc-fast-wasm sharc-fast-cl sharc-native sharc-rig sharc-gen
sharc-stats bootstrap-emu digi-control digi-engine digi-coupled dkmidi dkbulk dkui-host digiemu-desktop dkheader dkrt-sdk dkrt-abi
dkrt-fit dkrt-lifecycle dkrt-link dkrt-svc-rt dkrt-test-support dkrt-svc-fx dkrt-svc-rows dkrt-svc-bitmap dkrt-svc-machines
dkrt-svc-lfo dkrt-svc-shortcuts dkrt-svc-samples dkrt-svc-project dkrt-svc-sequencer`.split(/\s+/);
const RUNTIME_MANIFEST = 'runtime/core/src/rs/Cargo.toml';

const args = process.argv.slice(2);
const check = args.includes('--check');
const files = args.filter((a) => !a.startsWith('--'));
const run = (cmd, a) => spawnSync(cmd, a, { stdio: 'inherit' }).status ?? 1;
const cargo = (a) => run('node', ['tools/nx/rust-env.mjs', '--', 'cargo', 'fmt', ...(check ? ['--check'] : []), ...a]);

if (files.length > 0) {
  let status = 0;
  for (const f of files) {
    const a = [...rustfmtArgs(f), ...(check ? ['--check'] : []), f];
    status ||= run('rustfmt', a);
  }
  process.exit(status);
}
process.exit(cargo(CRATES.flatMap((c) => ['-p', c])) || cargo(['--manifest-path', RUNTIME_MANIFEST]));
