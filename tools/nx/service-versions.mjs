// Service versions: a change to what a service provides needs a bump of its version (docs/plans/sdk-versioning-by-service.md).
// A service's surface (service-surface.mjs) is compared with its committed baseline, services/<service>/dks/surface.toml,
// taken at an earlier version. Cargo-style: below 1.0 a break needs a MINOR, at 1.0 and above a MAJOR; an addition needs
// at least a PATCH. Breaking: an import removed or with a changed signature, a record kind removed or with a changed
// kind number or length. `nx release version` bumps the version and refreshes the baseline together. Each provided import's
// `since` must also be at most its service's version.
//
//   node tools/nx/service-versions.mjs          check
//   node tools/nx/service-versions.mjs --write  refresh the baselines (or make a missing one) of services whose bump is enough
import { readFileSync, writeFileSync, existsSync, globSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { parseBaseline, renderSurface, surfaceOf } from './service-surface.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

const parts = (v) => v.split('.').map(Number);
/** Negative, zero or positive: `a` against `b`, both major.minor.patch. */
export function compareVersions(a, b) {
  const x = parts(a);
  const y = parts(b);
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

/** What differs: `breaking` and `added` as readable lines. */
function changes(baseline, current) {
  const breaking = [];
  const added = [];
  const diff = (what, was, now, same) => {
    const have = new Map(now.map((x) => [x.name, x]));
    for (const w of was) {
      const n = have.get(w.name);
      if (!n) breaking.push(`${what} ${w.name} removed`);
      else if (!same(w, n)) breaking.push(`${what} ${w.name} changed`);
    }
    const had = new Set(was.map((x) => x.name));
    for (const n of now) if (!had.has(n.name)) added.push(`${what} ${n.name} added`);
  };
  diff('import', baseline.imports, current.imports, (a, b) => a.sig === b.sig);
  diff('record', baseline.records, current.records, (a, b) => a.kind === b.kind && a.len === b.len);
  return { breaking, added };
}

/**
 * The decision: the baseline (undefined when none is committed) and the current surface, with the service version.
 * `status` is `ok`, `stale` (the bump is enough, the baseline is not refreshed), `missing` (no baseline) or `fail`.
 */
export function verdict(baseline, current, version) {
  if (!baseline) return { status: 'missing', message: 'no baseline: run node tools/nx/service-versions.mjs --write' };
  if (compareVersions(version, baseline.version) < 0)
    return { status: 'fail', message: `version ${version} is below the baseline's ${baseline.version}` };
  const { breaking, added } = changes(baseline, current);
  if (!breaking.length && !added.length) return { status: 'ok' };
  const base = parts(baseline.version);
  const now = parts(version);
  const major = base[0] >= 1;
  const enough = breaking.length
    ? major
      ? now[0] > base[0]
      : now[0] > base[0] || now[1] > base[1]
    : compareVersions(version, baseline.version) > 0;
  if (!enough) {
    const bump = breaking.length ? (major ? 'major' : 'minor') : 'patch';
    return {
      status: 'fail',
      message: `${[...breaking, ...added].join(', ')} since ${baseline.version}: needs a ${bump} bump (pnpm nx:pilot release version ${bump} --projects=core/services/${current.service})`,
    };
  }
  return { status: 'stale', message: 'baseline stale: run node tools/nx/service-versions.mjs --write' };
}

/** The provided imports of a service whose `since` is above the service version, as lines. */
export function sinceFailures(imports, version) {
  return imports
    .filter((i) => compareVersions(i.since, version) > 0)
    .map((i) => `import ${i.name} has since ${i.since}, above the service version ${version}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const write = process.argv.includes('--write');
  const sdkText = readFileSync(join(root, 'sdk/sdk.toml'), 'utf8');
  const sdk = parse(sdkText);
  const bad = [];
  let count = 0;
  for (const manifest of globSync('services/*/dks/module.toml', { cwd: root }).sort()) {
    const moduleText = readFileSync(join(root, manifest), 'utf8');
    const { module: m } = parse(moduleText);
    if (m.role !== 'service' || m.category === 'test') continue;
    count++;
    const current = surfaceOf(sdkText, moduleText);
    const surfacePath = join(dirname(manifest), 'surface.toml');
    const baseline = existsSync(join(root, surfacePath))
      ? parseBaseline(readFileSync(join(root, surfacePath), 'utf8'))
      : undefined;
    const result = verdict(baseline, current, m.version);
    const since = sinceFailures(
      (sdk.import ?? []).filter((i) => i.provided === true && i.service === current.service),
      m.version,
    );
    for (const line of since) bad.push(`${current.service}: ${line}`);
    if (write && result.status !== 'fail') {
      writeFileSync(join(root, surfacePath), renderSurface(current, m.version));
      console.log(`service-versions: ${current.service}: ${surfacePath} written at ${m.version}`);
    } else if (result.status !== 'ok') {
      bad.push(`${current.service}: ${result.message}`);
    }
  }
  if (bad.length) {
    console.error(`service-versions: ${bad.join('\n')}`);
    process.exit(1);
  }
  if (!write) console.log(`service-versions: ${count} services match their baselines`);
}
