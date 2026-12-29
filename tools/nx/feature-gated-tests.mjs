// Feature-gated test code needs a target that builds it (docs/TESTING.md "Feature-gated tests").
//
// Rust test code behind a cargo feature (`#[cfg(all(test, feature = "x"))]`, a `tests/*.rs` or `tests.rs` file with a `feature` cfg, a
// `#[cfg(feature = "x")]` on `mod tests` or a `#[test]` fn, `required-features` on a `[[test]]`) is never compiled unless a test target passes
// that feature: it can break unseen. This check fails for each crate and feature where no generated Nx target builds the crate's tests with the
// feature (`--features`, `--all-features`, or the feature is in the crate's `default` set; features that forward to it count). Gates that hold
// only through `any(test, feature = ...)` are built by every test run and are not listed.
//
// Fix: add the feature to `targets.rust-tests.metadata.features` in the crate's project.json ('feature,other').
//
//   node tools/nx/feature-gated-tests.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

const isTestFile = (rel) => /(^|\/)tests(\/|\.rs$)/.test(rel);
const featuresOf = (cfg) => [...cfg.matchAll(/feature\s*=\s*"([^"]+)"/g)].map((m) => m[1]);

/** The features whose absence leaves test code out, with the 1-based line: `rel` is the file path inside its crate. */
export function gatesOf(rel, text) {
  const lines = text.split('\n');
  const gates = [];
  lines.forEach((l, i) => {
    const m = /^\s*#!?\[cfg\((.*)\)\]\s*$/.exec(l);
    if (!m) return;
    const cfg = m[1];
    if (/\bnot\(/.test(cfg) || (/\bany\(/.test(cfg) && /\btest\b/.test(cfg))) return;
    const features = featuresOf(cfg);
    if (!features.length) return;
    const ahead = lines.slice(i + 1, i + 6).filter((x) => !/^\s*(#|\/\/)/.test(x) || /#\[test\]/.test(x));
    const testCode =
      /\ball\([^)]*\btest\b/.test(cfg) ||
      isTestFile(rel) ||
      lines.slice(i + 1, i + 6).some((x) => /#\[test\]/.test(x)) ||
      /^\s*(pub(\([a-z]+\))?\s+)?mod\s+\w*tests?\b/.test(ahead[0] ?? '');
    if (testCode) for (const feature of features) gates.push({ feature, line: i + 1 });
  });
  return gates;
}

/** The features a `[[test]]` entry requires. */
export const requiredFeatureGates = (manifest) =>
  (manifest.test ?? []).flatMap((t) =>
    (t['required-features'] ?? []).map((feature) => ({ feature, line: 0, name: t.name })),
  );

/** The features enabled by `list` and by the crate's `[features]` entries they forward to inside the crate. */
export function closure(list, table = {}) {
  const out = new Set();
  const visit = (f) => {
    if (out.has(f)) return;
    out.add(f);
    for (const e of table[f] ?? []) if (!e.includes('/') && !e.startsWith('dep:')) visit(e);
  };
  list.forEach(visit);
  return out;
}

/** The features one cargo test command enables for crate `name`, or null when it is no test command of that crate. */
export function featuresOfCommand(command, name, table = {}) {
  if (!/cargo\s+(nextest\s+run|test)\b/.test(command)) return null;
  if (!new RegExp(`(?:-p|--package)\\s+${name}(?:\\s|$)`).test(command) && !command.includes('--manifest-path'))
    return null;
  if (/--all-features/.test(command)) return new Set(Object.keys(table));
  const given = [...command.matchAll(/--features[ =]([^\s'"]+)/g)].flatMap((m) => m[1].split(','));
  const noDefault = /--no-default-features/.test(command);
  return closure([...(noDefault ? [] : ['default']), ...given], table);
}

/** Fail lines for `gates` ({ crate, feature, where }) given `covered` (crate -> Set of features some test target builds). */
export function judge(gates, covered) {
  const out = [];
  const seen = new Set();
  for (const g of gates) {
    if (covered.get(g.crate)?.has(g.feature)) continue;
    const key = `${g.crate}\0${g.feature}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(
      `${g.where}: test code gated on feature "${g.feature}" of ${g.crate} is built by no test target. Add it to targets.rust-tests.metadata.features in the project.json of ${g.crate} so the crate's rust-tests build it.`,
    );
  }
  return { fail: out.length > 0, out };
}

// The cargo test commands of the generated Rust targets: `crate name -> [command]` and the crate directories.
async function generatedCommands() {
  const { createNodesV2 } = await import('./plugins/cargo-crates.mjs');
  const [[, { projects }]] = createNodesV2[1](['Cargo.toml'], {}, { workspaceRoot: root });
  const byCrate = new Map();
  for (const p of Object.values(projects)) {
    const cmds = Object.values(p.targets)
      .flatMap((t) => [t.options?.command, ...(t.options?.commands ?? [])])
      .filter(Boolean);
    byCrate.set(p.name, { dir: p.root, cmds });
  }
  return byCrate;
}

async function main() {
  const files = execFileSync('git', ['ls-files', '-z', '*.rs', '*Cargo.toml'], { cwd: root, maxBuffer: 1 << 28 })
    .toString()
    .split('\0')
    .filter(Boolean)
    .filter((p) => existsSync(join(root, p)));
  const manifests = new Map(); // crate dir -> { name, features, test }
  for (const f of files.filter((p) => p.endsWith('Cargo.toml'))) {
    const t = parse(readFileSync(join(root, f), 'utf8'));
    if (t.package?.name)
      manifests.set(posix.dirname(f), { name: t.package.name, features: t.features ?? {}, test: t.test, manifest: f });
  }
  const crateOf = (f) => {
    for (let d = posix.dirname(f); ; d = posix.dirname(d)) {
      if (manifests.has(d)) return d;
      if (d === '.') return null;
    }
  };
  const gates = [];
  for (const m of manifests.values())
    for (const g of requiredFeatureGates(m))
      gates.push({ crate: m.name, feature: g.feature, where: `${m.manifest} [[test]] ${g.name}` });
  for (const f of files.filter((p) => p.endsWith('.rs'))) {
    const dir = crateOf(f);
    if (dir === null) continue;
    const rel = dir === '.' ? f : f.slice(dir.length + 1);
    for (const g of gatesOf(rel, readFileSync(join(root, f), 'utf8')))
      gates.push({ crate: manifests.get(dir).name, feature: g.feature, where: `${f}:${g.line}` });
  }
  const generated = await generatedCommands();
  const covered = new Map();
  for (const m of manifests.values()) {
    // A crate with no generated project (a standalone service crate) runs `cargo nextest run` with its default features only.
    const cmds = generated.get(m.name)?.cmds ?? [`cargo nextest run -p ${m.name}`];
    const sets = cmds.map((c) => featuresOfCommand(c, m.name, m.features)).filter(Boolean);
    covered.set(m.name, new Set(sets.flatMap((s) => [...s])));
  }
  const { fail, out } = judge(gates, covered);
  console.log(`feature-gated-tests: ${gates.length} gates in ${new Set(gates.map((g) => g.crate)).size} crates`);
  if (fail) {
    for (const l of out) console.error(l);
    process.exit(1);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
