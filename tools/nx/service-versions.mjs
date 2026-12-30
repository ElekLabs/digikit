// Service versions: a change to what a service provides needs a bump of its version (docs/plans/sdk-versioning-by-service.md).
// A service's surface (service-surface.mjs) is compared with its committed baseline, services/<service>/dks/surface.toml,
// taken at an earlier version. A service without that file is compared with what it is at the merge-base with origin/main; one that is
// not there either is new: nothing was released, so it has nothing to break and no baseline yet. Cargo-style: below 1.0 a break needs a MINOR, at 1.0 and above a MAJOR; an addition needs
// at least a PATCH. Breaking: an import removed or with a changed signature, a record kind removed or with a changed
// kind number or length. `nx release version` bumps the version and refreshes the baseline together. Each provided import's
// `since` must be at most its service's version and on its current scale: in 0.x the service's MAJOR.MINOR, from 1.0 its MAJOR
// (a module's need for a service is the newest `since` it calls, and the loader accepts only that MINOR, or MAJOR). A bump
// raises the `since` of the service's imports to the new MAJOR.MINOR.0 (`raiseSince`, run by the release version action).
//
//   node tools/nx/service-versions.mjs          check
//   node tools/nx/service-versions.mjs --write  refresh the baselines (or make a missing one) of services whose bump is enough
import { readFileSync, writeFileSync, existsSync, globSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { filesAtMergeBase, textAtMergeBase } from '../lint/ratchet.mjs';
import {
  parseBaseline,
  providedImports,
  readDeclFiles,
  readSdk,
  renderSurface,
  surfaceChanges,
  surfaceOf,
} from './service-surface.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

const parts = (v) => v.split('.').map(Number);
/** Negative, zero or positive: `a` against `b`, both major.minor.patch. */
export function compareVersions(a, b) {
  const x = parts(a);
  const y = parts(b);
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

/**
 * The decision: the baseline (undefined for a new service) and the current surface, with the service version.
 * `status` is `ok`, `new` (nothing to compare with), `stale` (the bump is enough, the baseline is not refreshed) or `fail`.
 */
export function verdict(baseline, current, version) {
  if (!baseline) return { status: 'new' };
  if (compareVersions(version, baseline.version) < 0)
    return { status: 'fail', message: `version ${version} is below the baseline's ${baseline.version}` };
  const { breaking, added } = surfaceChanges(baseline, current);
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

/**
 * The baseline of a service without surface.toml: its surface and version at the merge-base, from the manifest, its imports file and the
 * import order as they were there; undefined when the merge-base has no such service. `textAt(path)` reads a file there.
 */
export function releasedBaseline(textAt, manifest, importFiles) {
  const moduleText = textAt(manifest);
  if (moduleText === undefined) return undefined;
  const { module: m } = parse(moduleText);
  // A service's imports are in its provider's file, or a call in a file of its own: `importFiles` names them all.
  const names = importFiles ?? [`${m.id.split('/').at(-1)}.toml`];
  const files = Object.fromEntries(names.map((n) => [`imports/${n}`, textAt(`sdk/decl/imports/${n}`) ?? '']));
  files['imports/order.toml'] = textAt('sdk/decl/imports/order.toml') ?? 'order = []';
  return { ...surfaceOf(files, moduleText), version: m.version };
}

/** The oldest `since` a provided import of a service at `version` may carry: x.y.0 below 1.0, x.0.0 from 1.0. */
function sinceFloor(version) {
  const [major, minor] = parts(version);
  return major >= 1 ? `${major}.0.0` : `${major}.${minor}.0`;
}

/** The provided imports of a service whose `since` is above the service version or below its scale, as lines. */
export function sinceFailures(imports, version) {
  const floor = sinceFloor(version);
  return imports.flatMap((i) => {
    if (compareVersions(i.since, version) > 0)
      return [`import ${i.name} has since ${i.since}, above the service version ${version}`];
    if (compareVersions(i.since, floor) < 0)
      return [
        `import ${i.name} has since ${i.since}, below ${floor}, the floor of service version ${version}: raise it to ${floor} in its declaration under sdk/decl/imports (a loader accepts a need only on the provider's own ${parts(version)[0] >= 1 ? 'MAJOR' : 'MINOR'}; a release bump does this)`,
      ];
    return [];
  });
}

/** `sdkText` with the `since` of each import `service` provides raised to the service's floor at `version` where it is below. */
export function raiseSince(sdkText, service, version) {
  const floor = sinceFloor(version);
  const lines = sdkText.split('\n');
  let provided = false;
  return lines
    .map((line) => {
      if (line.startsWith('[[')) provided = false;
      if (/^service[ \t]*=/.test(line)) provided = line.includes(`"${service}"`);
      const m = /^(since[ \t]*=[ \t]*")([^"]*)(".*)$/.exec(line);
      return provided && m && compareVersions(m[2], floor) < 0 ? m[1] + floor + m[3] : line;
    })
    .join('\n');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const write = process.argv.includes('--write');
  const sdkFiles = readDeclFiles(root);
  const sdk = readSdk(sdkFiles);
  const bad = [];
  let count = 0;
  for (const manifest of globSync('services/*/dks/module.toml', { cwd: root }).toSorted()) {
    const moduleText = readFileSync(join(root, manifest), 'utf8');
    const { module: m } = parse(moduleText);
    if (m.role !== 'service' || m.category === 'test') continue;
    count++;
    const current = surfaceOf(sdkFiles, moduleText);
    const surfacePath = join(dirname(manifest), 'surface.toml');
    const baseline = existsSync(join(root, surfacePath))
      ? parseBaseline(readFileSync(join(root, surfacePath), 'utf8'))
      : releasedBaseline((path) => textAtMergeBase(root, path), manifest, filesAtMergeBase(root, 'sdk/decl/imports'));
    const result = verdict(baseline, current, m.version);
    const since = sinceFailures(providedImports(sdk, current.service), m.version);
    for (const line of since) bad.push(`${current.service}: ${line}`);
    if (write && (result.status === 'ok' || result.status === 'stale')) {
      writeFileSync(join(root, surfacePath), renderSurface(current, m.version));
      console.log(`service-versions: ${current.service}: ${surfacePath} written at ${m.version}`);
    } else if (result.status !== 'ok' && result.status !== 'new') {
      bad.push(`${current.service}: ${result.message}`);
    }
  }
  if (bad.length) {
    console.error(`service-versions: ${bad.join('\n')}`);
    process.exit(1);
  }
  if (!write) console.log(`service-versions: ${count} services match their baselines`);
}
