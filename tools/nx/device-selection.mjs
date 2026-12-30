// Which device tests the changed files select, by folder (docs/TESTING.md "Device test selection by ownership"). Pure: the callers give
// the graph nodes, the changed files and the data. Nothing predicts bytes: a run whose image, daemon and packs did not move replays.
import { dirname, matchesGlob } from 'node:path';
import { leavesOf, ownerOf } from './device-owners.mjs';
import { deviceOfLeaf } from './primary-device.mjs';
import { classify, recordsOf } from './runtime-areas.mjs';
import { gateTestTargets, levelNameOf } from './test-levels.mjs';
import { isTestCode } from './test-source.mjs';

const ownerOfTest = (path) => /^(.*)\/tests\//.exec(path)?.[1];
// Markdown is left out before this. An object's sidecar (`*.dko.prov.json`) counts: it says that the object was rebuilt from other sources.
const isProduct = (file, root) => !isTestCode(file.slice(root.length + 1));

const deviceTests = (projects) =>
  projects.flatMap(({ name, root, targets, metadata }) =>
    (metadata?.runtimeAcceptance ?? []).flatMap((rec) =>
      (rec.files ?? []).map((file) => ({
        project: name,
        file,
        path: `${root}/${file}`,
        dsp: rec.dsp ?? 'zero',
        everyDevice: rec.everyDevice === true,
        targets: leavesOf(file, targets),
        full: leavesOf(file, targets, 'test-device-full'), // a full-tier-only file has no merge leaves
      })),
    ),
  );

const E2E = gateTestTargets().filter((target) => levelNameOf('', target) === 'e2e'); // suites run whole
/** `{ tests: [{ project, file, dsp, targets, why }], basic: [why], conformance, suites: [{ id, why }] }`, each why `{ rule, file }`. */
export const selectDeviceTests = ({ projects, changed, areas, shared, parts = {}, primary, allDevices = false }) => {
  const tests = deviceTests(projects);
  const owners = [...new Set(tests.map((t) => ownerOfTest(t.path)).filter(Boolean))];
  owners.sort((a, b) => b.length - a.length); // the deepest owner first
  const picks = new Map(); // test -> { targets, why }
  const basic = [];
  const conformance = new Map();
  const suites = new Map();
  const suiteProjects = projects.filter((p) => /(^|\/)tests\//.test(p.root) && !p.metadata?.runtimeAcceptance);
  const suite = (rule, file, match) => {
    for (const { name, targets } of suiteProjects.filter(match))
      for (const id of targets.filter((t) => E2E.includes(t)).map((t) => `${name}:${t}`))
        suites.set(id, [...(suites.get(id) ?? []), { rule, file }]);
  };
  const onPrimary = (target) => deviceOfLeaf(target) === primary;
  const pick = (rule, file, match) => {
    for (const test of tests.filter(match)) {
      const all = rule === 'test' && !test.targets.length ? test.full : test.targets;
      const narrow = rule !== 'test' && !allDevices && !test.everyDevice && all.some(onPrimary);
      const got = picks.get(test) ?? { targets: new Set(), why: [] };
      for (const target of narrow ? all.filter(onPrimary) : all) got.targets.add(target);
      got.why.push({ rule, file });
      if (got.targets.size) picks.set(test, got);
    }
  };
  for (const file of changed) {
    if (file.startsWith('docs/') || file.endsWith('.md')) continue;
    const owned = Object.keys(parts).filter((o) => parts[o].some((glob) => matchesGlob(file, glob)));
    const paths = [file, ...owned.map((o) => `${o}/${file}`)]; // where the file lies and where `parts` counts it
    suite('folder', file, (p) => paths.some((path) => path.startsWith(`${p.root}/`)));
    if (file.endsWith('.device.test.ts')) {
      pick('test', file, (t) => t.path === file);
      continue;
    }
    const area = classify(file, areas);
    if (area?.kind === 'host-proven') continue;
    if (paths.some((path) => !isTestCode(path) && shared.some((glob) => matchesGlob(path, glob))))
      basic.push({ rule: 'basic-check', file });
    const module = ownerOf(file, projects);
    if (module?.targets.includes('test-conformance') && isProduct(file, module.root)) {
      const id = `${module.name}:test-conformance`;
      conformance.set(id, [...(conformance.get(id) ?? []), { rule: 'conformance', file }]);
    }
    const at = paths.findLast((path) => !isTestCode(path)) ?? file; // a product part counts as a file of its owner
    const owner = owners.find((o) => at.startsWith(`${o}/`));
    if ((owner ? at.slice(owner.length + 1) : at).startsWith('tests/')) {
      // a file directly in a `tests` folder picks none
      if (!/(^|\/)tests$/.test(dirname(file))) pick('folder', file, (t) => dirname(t.path) === dirname(file));
    } else if (area) {
      // runtime/core: by area, not by owner
      const entries = (area.areas ?? []).flatMap((name) => areas.areas[name].tests);
      const named = new Set(entries.flatMap((e) => recordsOf(e, projects)).map((r) => `${r.project}:${r.file}`));
      pick('area', file, (t) => named.has(`${t.project}:${t.file}`));
    } else if (owner && owner !== 'runtime/core' && isProduct(at, owner)) {
      pick('owner', file, (t) => ownerOfTest(t.path) === owner);
      suite('owner', file, (p) => p.root.startsWith(`${owner}/tests/`));
    }
  }
  return {
    tests: [...picks].map(([test, { targets, why }]) => ({ ...test, targets: [...targets], why })),
    basic,
    conformance: [...conformance].map(([id, why]) => ({ id, why })),
    suites: [...suites].map(([id, why]) => ({ id, why })),
  };
};
