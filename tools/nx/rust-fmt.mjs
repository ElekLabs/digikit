// The Rust formatting check and fixer: `cargo fmt` over the workspace crates and the runtime crate, or `rustfmt` over given files.
// Usage: node tools/nx/rust-fmt.mjs [--check] [FILE.rs...]
//   no files: cargo fmt (--check with --check) on CRATES and the runtime crate; dkfw is left out, its crate root is generated.
//   files:    the files CI covers (rust-files.mjs: a crate of CRATES or the runtime crate), through rustfmt with the edition and rustfmt.toml of each file's crate (rust-edition.mjs), as cargo fmt resolves them; this is
//             the pre-commit form. rustfmt follows a file's `mod` lines, so a changed crate root formats its children.
// CI's `workspace:rust-fmt` runs `--check`; `mise run fmt:rust` fixes.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { rustfmtArgs } from './rust-edition.mjs';
import { CRATES, RUNTIME_MANIFEST, checkedByCi } from './rust-files.mjs';

const args = process.argv.slice(2);
const check = args.includes('--check');
const readManifest = (d) => (existsSync(`${d}/Cargo.toml`) ? readFileSync(`${d}/Cargo.toml`, 'utf8') : null);
// the files cargo fmt would reach in CI; a staged file of another crate (dkfw, outside CRATES) is left alone
const files = args.filter((a) => !a.startsWith('--'));
const covered = files.filter((f) => checkedByCi(f, readManifest));
const run = (cmd, a) => spawnSync(cmd, a, { stdio: 'inherit' }).status ?? 1;
const cargo = (a) => run('node', ['tools/nx/rust-env.mjs', '--', 'cargo', 'fmt', ...(check ? ['--check'] : []), ...a]);

if (files.length > 0) {
  let status = 0;
  for (const f of covered) {
    const a = [...rustfmtArgs(f), ...(check ? ['--check'] : []), f];
    status ||= run('rustfmt', a);
  }
  process.exit(status);
}
process.exit(cargo(CRATES.flatMap((c) => ['-p', c])) || cargo(['--manifest-path', RUNTIME_MANIFEST]));
